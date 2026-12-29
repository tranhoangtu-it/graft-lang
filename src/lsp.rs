//! `graft lsp`: a language server over stdin and stdout, JSON-RPC with a
//! `Content-Length` before every message.
//!
//! One thread reads, and this one works: it takes all that has arrived before it looks at
//! the program again, so that only the newest text is checked, and answers nothing that was
//! cancelled meanwhile.

mod complete;
mod describe;
mod edit;
mod index;
mod query;
mod recover;
mod text;
mod workspace;

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{self, BufRead, Read, Write};
use std::sync::mpsc;
use std::thread;

use crate::json::{self, escape, Json};

use text::{key_of_path, path_of_uri, range_json, Lines};
use workspace::{Doc, Proj, Workspace};

/// A message longer than this is not one of an editor.
const MOST_BYTES: usize = 256 << 20;

const METHOD_NOT_FOUND: i32 = -32601;
const INVALID_PARAMS: i32 = -32602;
const PARSE_ERROR: i32 = -32700;
const CANCELLED: i32 = -32800;
const REQUEST_FAILED: i32 = -32803;

/// The next message; nothing when the editor closed the stream or sent what cannot be one.
fn read_message(input: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.by_ref().take(8192).read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            if length.is_some() {
                break;
            }
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let length = length.filter(|l| *l <= MOST_BYTES)?;
    let mut body = Vec::new();
    input.take(length as u64).read_to_end(&mut body).ok()?;
    (body.len() == length).then_some(body)
}

/// The id of a request, written as it came.
fn id_of(message: &Json) -> Option<String> {
    match message.get("id")? {
        Json::Num(n) => Some(format!("{}", *n as i64)),
        Json::Str(s) => Some(escape(s)),
        _ => None,
    }
}

fn method_of(message: &Json) -> &str {
    message.get("method").and_then(Json::as_str).unwrap_or("")
}

struct Server {
    workspace: Workspace,
    /// What was last said about the errors of each file.
    published: HashMap<String, String>,
    /// The files whose text changed since then.
    touched: HashSet<String>,
    shut_down: bool,
    out: io::Stdout,
}

impl Server {
    fn send(&mut self, body: &str) {
        let mut out = self.out.lock();
        let wrote = write!(out, "Content-Length: {}\r\n\r\n{body}", body.len());
        // Nobody listens any more.
        if wrote.and_then(|()| out.flush()).is_err() {
            std::process::exit(0);
        }
    }

    fn reply(&mut self, id: &str, result: &str) {
        self.send(&format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}"
        ));
    }

    fn refuse(&mut self, id: &str, code: i32, message: &str) {
        self.send(&format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":{code},\"message\":{}}}}}",
            escape(message)
        ));
    }

    /// Checks what changed and says what is wrong in each file.
    fn publish(&mut self) {
        let mut now: HashMap<String, (String, String)> = HashMap::new();
        for proj in &mut self.workspace.projects {
            proj.analyze();
            for file in 0..proj.units.len() {
                let uri = proj.uri(file).to_string();
                let found = diagnostics(proj, file);
                let key = proj.units[file].key.clone();
                now.insert(uri, (found, key));
            }
        }
        let mut messages = Vec::new();
        for (uri, (found, key)) in &now {
            let before = self.published.get(uri).map(String::as_str);
            let is_new = before.unwrap_or("[]") != found;
            if is_new || self.touched.contains(key) {
                let version = self.workspace.docs.get(key).map(|d| d.version);
                messages.push(published(uri, version, found));
            }
        }
        for (uri, before) in &self.published {
            if !now.contains_key(uri) && before != "[]" {
                messages.push(published(uri, None, "[]"));
            }
        }
        self.published = now.into_iter().map(|(u, (d, _))| (u, d)).collect();
        self.touched.clear();
        messages.sort();
        for m in messages {
            self.send(&m);
        }
    }

    fn notification(&mut self, method: &str, params: &Json) {
        let document = params.get("textDocument");
        let uri = document.and_then(|d| d.get("uri")).and_then(Json::as_str);
        let version = document
            .and_then(|d| d.get("version"))
            .and_then(Json::as_usize)
            .unwrap_or(0) as i64;
        match (method, uri) {
            ("textDocument/didOpen", Some(uri)) => {
                let Some(text) = document.and_then(|d| d.get("text")).and_then(Json::as_str) else {
                    return;
                };
                let (key, path) = key_of(uri);
                let doc = Doc {
                    uri: uri.to_string(),
                    path,
                    text: text.trim_start_matches('\u{feff}').to_string(),
                    version,
                };
                self.workspace.docs.insert(key.clone(), doc);
                self.touched.insert(key.clone());
                self.workspace.rescan();
                self.workspace.edited(&key);
            }
            ("textDocument/didChange", Some(uri)) => {
                let (key, _) = key_of(uri);
                let Some(doc) = self.workspace.docs.get_mut(&key) else {
                    return;
                };
                let changes = params.get("contentChanges").and_then(Json::as_arr);
                for change in changes.unwrap_or_default() {
                    apply_change(&mut doc.text, change);
                }
                doc.version = version;
                self.touched.insert(key.clone());
                self.workspace.edited(&key);
            }
            ("textDocument/didClose", Some(uri)) => {
                let (key, _) = key_of(uri);
                self.workspace.docs.remove(&key);
                self.workspace.rescan();
            }
            ("textDocument/didSave", _) | ("workspace/didChangeWatchedFiles", _) => {
                self.workspace.rescan();
            }
            ("workspace/didChangeWorkspaceFolders", _) => {
                let event = params.get("event");
                let paths = |name: &str| {
                    let list = event.and_then(|e| e.get(name)).and_then(Json::as_arr);
                    let uris = list.unwrap_or_default().iter();
                    uris.filter_map(|f| path_of_uri(f.get("uri")?.as_str()?))
                        .collect::<Vec<_>>()
                };
                let gone: Vec<String> = paths("removed").iter().map(|p| key_of_path(p)).collect();
                let folders = &mut self.workspace.folders;
                folders.retain(|f| !gone.contains(&key_of_path(f)));
                folders.extend(paths("added"));
                self.workspace.rescan();
            }
            _ => {}
        }
    }

    fn request(&mut self, id: &str, method: &str, params: &Json) {
        match method {
            "initialize" => {
                self.workspace.folders = open_folders(params);
                return self.reply(id, CAPABILITIES);
            }
            "shutdown" => {
                self.shut_down = true;
                return self.reply(id, "null");
            }
            "workspace/symbol" => {
                let query = params.get("query").and_then(Json::as_str).unwrap_or("");
                if self.workspace.projects.is_empty() {
                    self.workspace.rescan();
                }
                let mut found = Vec::new();
                for proj in &mut self.workspace.projects {
                    proj.analyze();
                    query::workspace_symbols(proj, query, &mut found);
                }
                return self.reply(id, &format!("[{}]", found.join(",")));
            }
            _ => {}
        }
        if !METHODS.contains(&method) {
            let message = format!("`{method}` is not known to this server");
            return self.refuse(id, METHOD_NOT_FOUND, &message);
        }
        let uri = params.get("textDocument").and_then(|d| d.get("uri"));
        let Some(uri) = uri.and_then(Json::as_str) else {
            return self.refuse(id, INVALID_PARAMS, "there is no `textDocument.uri`");
        };
        let (key, _) = key_of(uri);
        let Some((proj, file)) = self.workspace.find(&key) else {
            return self.reply(id, "null");
        };
        match answer(proj, file, method, params) {
            Ok(result) => self.reply(id, &result),
            Err(message) => self.refuse(id, REQUEST_FAILED, &message),
        }
    }
}

/// The requests about one file.
const METHODS: [&str; 12] = [
    "textDocument/hover",
    "textDocument/definition",
    "textDocument/references",
    "textDocument/documentHighlight",
    "textDocument/documentSymbol",
    "textDocument/completion",
    "textDocument/signatureHelp",
    "textDocument/formatting",
    "textDocument/codeAction",
    "textDocument/prepareRename",
    "textDocument/rename",
    "textDocument/diagnostic",
];

fn offset(proj: &Proj, file: usize, position: Option<&Json>) -> Option<usize> {
    let number = |name: &str| position?.get(name)?.as_usize();
    let (line, column) = (number("line")?, number("character")?);
    let text = proj.text(file);
    Some(Lines::new(text).offset(text, line, column))
}

fn answer(proj: &Proj, file: usize, method: &str, params: &Json) -> Result<String, String> {
    let at = || {
        offset(proj, file, params.get("position")).ok_or_else(|| "there is no position".to_string())
    };
    Ok(match method {
        "textDocument/hover" => query::hover(proj, file, at()?),
        "textDocument/definition" => query::definition(proj, file, at()?),
        "textDocument/references" => {
            let context = params.get("context");
            let with = context.and_then(|c| c.get("includeDeclaration"));
            query::references(proj, file, at()?, with != Some(&Json::Bool(false)))
        }
        "textDocument/documentHighlight" => query::highlights(proj, file, at()?),
        "textDocument/documentSymbol" => query::document_symbols(proj, file),
        "textDocument/completion" => complete::completion(proj, file, at()?),
        "textDocument/signatureHelp" => complete::signature_help(proj, file, at()?),
        "textDocument/formatting" => edit::formatting(proj, file),
        "textDocument/codeAction" => {
            let range = params.get("range");
            let end = |name: &str| offset(proj, file, range.and_then(|r| r.get(name)));
            let context = params.get("context");
            let only = context.and_then(|c| c.get("only")).and_then(Json::as_arr);
            let only: Vec<String> = only
                .unwrap_or_default()
                .iter()
                .filter_map(|k| k.as_str().map(str::to_string))
                .collect();
            let (from, to) = (end("start").unwrap_or(0), end("end"));
            edit::code_actions(proj, file, from, to.unwrap_or(from), &only)
        }
        "textDocument/prepareRename" => edit::prepare_rename(proj, file, at()?)?,
        "textDocument/rename" => {
            let new = params.get("newName").and_then(Json::as_str);
            edit::rename(proj, file, at()?, new.ok_or("there is no new name")?)?
        }
        _ => format!(
            "{{\"kind\":\"full\",\"items\":{}}}",
            diagnostics(proj, file)
        ),
    })
}

/// The errors of one file, as the protocol has them.
fn diagnostics(proj: &Proj, file: usize) -> String {
    let path = proj.code.files.get(file).map_or("", |f| &f.path);
    let mut of_file = proj
        .diagnostics
        .iter()
        .filter(|d| d.file == path)
        .peekable();
    if of_file.peek().is_none() {
        return "[]".to_string();
    }
    let (text, lines) = (proj.text(file), proj.lines(file));
    let out: Vec<String> = of_file
        .map(|d| {
            let start = lines.offset_of(text, d.start);
            let end = lines.offset_of(text, d.end).max(start);
            let range = range_json(lines.position(text, start), lines.position(text, end));
            format!(
                "{{\"range\":{range},\"severity\":1,\"code\":{},\"source\":\"graft\",\"message\":{}}}",
                escape(&d.code),
                escape(&crate::diag::shortened(&d.message))
            )
        })
        .collect();
    format!("[{}]", out.join(","))
}

fn published(uri: &str, version: Option<i64>, diagnostics: &str) -> String {
    let version = version.map_or(String::new(), |v| format!("\"version\":{v},"));
    format!(
        "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/publishDiagnostics\",\"params\":{{\"uri\":{},{version}\"diagnostics\":{diagnostics}}}}}",
        escape(uri)
    )
}

/// What a file is known by, and its path if it has one.
fn key_of(uri: &str) -> (String, Option<std::path::PathBuf>) {
    match path_of_uri(uri) {
        Some(path) => (key_of_path(&path), Some(path)),
        None => (uri.to_string(), None),
    }
}

fn apply_change(text: &mut String, change: &Json) {
    let Some(new) = change.get("text").and_then(Json::as_str) else {
        return;
    };
    let Some(range) = change.get("range") else {
        *text = new.trim_start_matches('\u{feff}').to_string();
        return;
    };
    let lines = Lines::new(text);
    let end = |name: &str| {
        let position = range.get(name)?;
        let number = |part: &str| position.get(part)?.as_usize();
        Some(lines.offset(text, number("line")?, number("character")?))
    };
    if let (Some(from), Some(to)) = (end("start"), end("end")) {
        text.replace_range(from.min(to)..to.max(from), new);
    }
}

fn open_folders(params: &Json) -> Vec<std::path::PathBuf> {
    let folders = params.get("workspaceFolders").and_then(Json::as_arr);
    let uris: Vec<&str> = match folders {
        Some(list) => list.iter().filter_map(|f| f.get("uri")?.as_str()).collect(),
        None => params
            .get("rootUri")
            .and_then(Json::as_str)
            .into_iter()
            .collect(),
    };
    uris.into_iter().filter_map(path_of_uri).collect()
}

const CAPABILITIES: &str = concat!(
    "{\"capabilities\":{",
    "\"positionEncoding\":\"utf-16\",",
    "\"textDocumentSync\":{\"openClose\":true,\"change\":2,\"save\":true},",
    "\"hoverProvider\":true,",
    "\"definitionProvider\":true,",
    "\"referencesProvider\":true,",
    "\"documentHighlightProvider\":true,",
    "\"documentSymbolProvider\":true,",
    "\"workspaceSymbolProvider\":true,",
    "\"documentFormattingProvider\":true,",
    "\"codeActionProvider\":{\"codeActionKinds\":[\"quickfix\",\"source.fixAll.graft\"]},",
    "\"renameProvider\":{\"prepareProvider\":true},",
    "\"completionProvider\":{\"triggerCharacters\":[\".\",\":\"]},",
    "\"signatureHelpProvider\":{\"triggerCharacters\":[\"(\",\",\"]},",
    "\"workspace\":{\"workspaceFolders\":{\"supported\":true,\"changeNotifications\":true}}",
    "},\"serverInfo\":{\"name\":\"graft\",\"version\":\"",
    env!("CARGO_PKG_VERSION"),
    "\"}}"
);

/// Serves until the editor says `exit` or closes the stream. The result is the exit code.
pub fn serve() -> i32 {
    let (sender, incoming) = mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        let stdin = io::stdin();
        let mut input = stdin.lock();
        while let Some(message) = read_message(&mut input) {
            if sender.send(message).is_err() {
                break;
            }
        }
    });
    let mut server = Server {
        workspace: Workspace::default(),
        published: HashMap::new(),
        touched: HashSet::new(),
        shut_down: false,
        out: io::stdout(),
    };
    let mut queue: VecDeque<Json> = VecDeque::new();
    let mut cancelled: HashSet<String> = HashSet::new();
    loop {
        let mut raw: Vec<Vec<u8>> = incoming.try_iter().collect();
        if raw.is_empty() && queue.is_empty() {
            server.publish();
            cancelled.clear();
            match incoming.recv() {
                Ok(first) => raw.push(first),
                Err(_) => break,
            }
        }
        for body in raw {
            let text = std::str::from_utf8(&body).ok();
            let Some(message) = text.and_then(|t| json::parse(t).ok()) else {
                server.refuse("null", PARSE_ERROR, "a message is not JSON");
                continue;
            };
            if method_of(&message) == "$/cancelRequest" {
                let params = message.get("params");
                cancelled.extend(params.and_then(id_of));
            } else {
                queue.push_back(message);
            }
        }
        let Some(message) = queue.pop_front() else {
            continue;
        };
        let null = Json::Null;
        let params = message.get("params").unwrap_or(&null);
        let method = method_of(&message);
        match id_of(&message) {
            // A reply to a request of ours, of which there is none.
            _ if method.is_empty() => {}
            Some(id) if cancelled.remove(&id) => {
                server.refuse(&id, CANCELLED, "cancelled");
            }
            Some(id) => server.request(&id, method, params),
            None if method == "exit" => return i32::from(!server.shut_down),
            None => server.notification(method, params),
        }
    }
    i32::from(!server.shut_down)
}
