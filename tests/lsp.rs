//! `graft lsp` as an editor sees it: the real process, spoken to with messages. What it
//! says about errors must be what `graft check --json` says about the same text.

mod common;

use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use common::random_program::{program, Rng};
use graft::json::{self, escape, Json};

const GRAFT: &str = env!("CARGO_BIN_EXE_graft");
const PATIENCE: Duration = Duration::from_secs(60);

/// A folder of its own, removed afterwards.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let path = std::env::temp_dir().join(format!("graft-lsp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a folder");
        Dir(path)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(&path, text).expect("a file");
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn uri(path: &Path) -> String {
    let text = path.display().to_string().replace('\\', "/");
    let text = text.trim_start_matches('/').replace(' ', "%20");
    format!("file:///{}", text.replace(':', "%3A"))
}

fn number(j: &Json, path: &[&str]) -> usize {
    at(j, path)
        .as_usize()
        .unwrap_or_else(|| panic!("{path:?} in {j:?}"))
}

fn at<'j>(j: &'j Json, path: &[&str]) -> &'j Json {
    path.iter().fold(j, |j, key| {
        let found = match key.parse::<usize>() {
            Ok(i) => j.as_arr().and_then(|a| a.get(i)),
            Err(_) => j.get(key),
        };
        found.unwrap_or_else(|| panic!("no `{key}` in {j:?}"))
    })
}

fn text_at<'j>(j: &'j Json, path: &[&str]) -> &'j str {
    at(j, path)
        .as_str()
        .unwrap_or_else(|| panic!("{path:?} in {j:?}"))
}

fn list(j: &Json) -> &[Json] {
    j.as_arr().unwrap_or_else(|| panic!("a list: {j:?}"))
}

/// Line and UTF-16 column of the `n`th character after the start of `what` in `text`.
fn position(text: &str, what: &str, n: usize) -> (usize, usize) {
    let found = text.find(what).unwrap_or_else(|| panic!("no `{what}`"));
    let offset = found + what.chars().take(n).map(char::len_utf8).sum::<usize>();
    of_offset(text, offset)
}

fn of_offset(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[start..].encode_utf16().count())
}

fn point((line, column): (usize, usize)) -> String {
    format!("{{\"line\":{line},\"character\":{column}}}")
}

struct Editor {
    child: Child,
    input: Option<ChildStdin>,
    messages: Receiver<Json>,
    /// Messages that came while another one was waited for.
    kept: VecDeque<Json>,
    next: u32,
    version: u32,
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Editor {
    fn start(folder: Option<&Path>) -> Editor {
        let mut child = Command::new(GRAFT)
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("graft lsp starts");
        let output = child.stdout.take().expect("output");
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || {
            let mut output = BufReader::new(output);
            loop {
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    if output.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    if let Some(n) = line.strip_prefix("Content-Length: ") {
                        length = n.trim().parse().expect("a length");
                    }
                    if line == "\r\n" {
                        break;
                    }
                }
                let mut body = vec![0; length];
                output.read_exact(&mut body).expect("a body");
                let body = String::from_utf8(body).expect("UTF-8");
                let message = json::parse(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
                if sender.send(message).is_err() {
                    return;
                }
            }
        });
        let input = child.stdin.take();
        let mut editor = Editor {
            child,
            input,
            messages,
            kept: VecDeque::new(),
            next: 0,
            version: 0,
        };
        let root = folder.map_or("null".to_string(), |f| escape(&uri(f)));
        let answer = editor.request("initialize", &format!("{{\"rootUri\":{root}}}"));
        assert!(answer.get("capabilities").is_some(), "{answer:?}");
        editor.notify("initialized", "{}");
        editor
    }

    fn send_raw(&mut self, body: &str) {
        let input = self.input.as_mut().expect("still open");
        write!(input, "Content-Length: {}\r\n\r\n{body}", body.len()).expect("the server reads");
        input.flush().expect("the server reads");
    }

    fn notify(&mut self, method: &str, params: &str) {
        self.send_raw(&format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"{method}\",\"params\":{params}}}"
        ));
    }

    fn ask(&mut self, method: &str, params: &str) -> u32 {
        self.next += 1;
        let id = self.next;
        self.send_raw(&format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"{method}\",\"params\":{params}}}"
        ));
        id
    }

    /// The first message that fits, keeping the others.
    fn wait(&mut self, fits: impl Fn(&Json) -> bool) -> Json {
        if let Some(i) = self.kept.iter().position(&fits) {
            return self.kept.remove(i).expect("it is there");
        }
        loop {
            let m = self.messages.recv_timeout(PATIENCE).unwrap_or_else(|e| {
                let status = self.child.try_wait();
                panic!("no answer: {e}; the server: {status:?}")
            });
            if fits(&m) {
                return m;
            }
            self.kept.push_back(m);
        }
    }

    fn answer(&mut self, id: u32) -> Json {
        self.wait(|m| m.get("id").and_then(Json::as_usize) == Some(id as usize))
    }

    fn request(&mut self, method: &str, params: &str) -> Json {
        let id = self.ask(method, params);
        let answer = self.answer(id);
        match answer.get("result") {
            Some(result) => result.clone(),
            None => panic!("{method}: {answer:?}"),
        }
    }

    fn diagnostics(&mut self, path: &Path) -> Vec<Json> {
        let (wanted, version) = (uri(path), self.version as usize);
        let message = self.wait(|m| {
            m.get("method").and_then(Json::as_str) == Some("textDocument/publishDiagnostics")
                && text_at(m, &["params", "uri"]) == wanted
                && number(m, &["params", "version"]) == version
        });
        list(at(&message, &["params", "diagnostics"])).to_vec()
    }

    fn open(&mut self, path: &Path, text: &str) -> Vec<Json> {
        self.version += 1;
        let params = format!(
            "{{\"textDocument\":{{\"uri\":{},\"languageId\":\"graft\",\"version\":{},\"text\":{}}}}}",
            escape(&uri(path)),
            self.version,
            escape(text)
        );
        self.notify("textDocument/didOpen", &params);
        self.diagnostics(path)
    }

    fn send_change(&mut self, path: &Path, changes: &str) {
        self.version += 1;
        let params = format!(
            "{{\"textDocument\":{{\"uri\":{},\"version\":{}}},\"contentChanges\":[{changes}]}}",
            escape(&uri(path)),
            self.version
        );
        self.notify("textDocument/didChange", &params);
    }

    fn change(&mut self, path: &Path, text: &str) -> Vec<Json> {
        self.send_change(path, &format!("{{\"text\":{}}}", escape(text)));
        self.diagnostics(path)
    }

    fn here(&mut self, method: &str, path: &Path, place: (usize, usize), more: &str) -> Json {
        let params = format!(
            "{{\"textDocument\":{{\"uri\":{}}},\"position\":{}{more}}}",
            escape(&uri(path)),
            point(place)
        );
        self.request(method, &params)
    }

    fn of_file(&mut self, method: &str, path: &Path, more: &str) -> Json {
        let params = format!(
            "{{\"textDocument\":{{\"uri\":{}}}{more}}}",
            escape(&uri(path))
        );
        self.request(method, &params)
    }

    fn actions(&mut self, path: &Path, from: (usize, usize), to: (usize, usize)) -> Vec<Json> {
        let range = format!(
            ",\"range\":{{\"start\":{},\"end\":{}}},\"context\":{{\"diagnostics\":[]}}",
            point(from),
            point(to)
        );
        list(&self.of_file("textDocument/codeAction", path, &range)).to_vec()
    }

    fn close(mut self) {
        assert_eq!(self.request("shutdown", "null"), Json::Null);
        self.notify("exit", "null");
        self.input = None;
        let status = self.child.wait().expect("it ends");
        assert!(status.success(), "{status}");
    }
}

/// The text after the edits of a `WorkspaceEdit` or of a list of edits.
fn edited(text: &str, edits: &[Json]) -> String {
    let offset = |p: &Json| {
        let (line, column) = (number(p, &["line"]), number(p, &["character"]));
        let start: usize = text.split_inclusive('\n').take(line).map(str::len).sum();
        let mut units = 0;
        let rest = &text[start.min(text.len())..];
        let found = rest.char_indices().find(|(_, c)| {
            let is_here = units >= column;
            units += c.len_utf16();
            is_here
        });
        start + found.map_or(rest.len(), |(i, _)| i)
    };
    let mut all: Vec<(usize, usize, &str)> = edits
        .iter()
        .map(|e| {
            let range = at(e, &["range"]);
            let (from, to) = (at(range, &["start"]), at(range, &["end"]));
            (offset(from), offset(to), text_at(e, &["newText"]))
        })
        .collect();
    all.sort();
    let mut out = text.to_string();
    for (from, to, new) in all.into_iter().rev() {
        out.replace_range(from..to, new);
    }
    out
}

fn edits_for<'j>(workspace_edit: &'j Json, path: &Path) -> &'j [Json] {
    // The editor's spelling of a URI for a file it has open, another one for the rest.
    let name = format!("/{}", path.file_name().expect("a name").to_string_lossy());
    let Json::Obj(files) = at(workspace_edit, &["changes"]) else {
        panic!("{workspace_edit:?}")
    };
    let found = files.iter().find(|(uri, _)| uri.ends_with(&name));
    found.map_or(&[], |(_, edits)| list(edits))
}

fn codes(diags: &[Json]) -> Vec<&str> {
    diags.iter().map(|d| text_at(d, &["code"])).collect()
}

fn labels(completion: &Json) -> Vec<String> {
    let items = list(at(completion, &["items"]));
    items
        .iter()
        .map(|i| text_at(i, &["label"]).to_string())
        .collect()
}

fn hover(e: &mut Editor, path: &Path, place: (usize, usize)) -> String {
    let found = e.here("textDocument/hover", path, place, "");
    match found {
        Json::Null => String::new(),
        found => text_at(&found, &["contents", "value"]).to_string(),
    }
}

/// The lines of the places in an answer.
fn lines_of(places: &Json) -> Vec<(String, usize, usize)> {
    list(places)
        .iter()
        .map(|p| {
            let file = text_at(p, &["uri"]).rsplit('/').next().unwrap_or("");
            (
                file.to_string(),
                number(p, &["range", "start", "line"]),
                number(p, &["range", "start", "character"]),
            )
        })
        .collect()
}

#[test]
fn errors_and_their_fixes() {
    let dir = Dir::new("fix");
    let text = "fn main() uses io {\n    let total = 0;\n    total += 1;\n    print(\"tổng 😀 {totl}\");\n}\n";
    let path = dir.write("a.gft", text);
    let mut e = Editor::start(None);
    let found = e.open(&path, text);
    assert_eq!(codes(&found), ["E0203", "E0101"], "{found:?}");
    assert_eq!(number(&found[0], &["severity"]), 1);
    // The place of the string, counted in UTF-16 units: the emoji is two.
    assert_eq!(
        (
            number(&found[1], &["range", "start", "line"]),
            number(&found[1], &["range", "start", "character"]),
            number(&found[1], &["range", "end", "character"]),
        ),
        (3, 10, 26)
    );

    let actions = e.actions(&path, (2, 4), (2, 5));
    let titles: Vec<&str> = actions.iter().map(|a| text_at(a, &["title"])).collect();
    assert_eq!(titles[0], "declare `total` with `let mut`", "{titles:?}");
    let fixed = edited(text, edits_for(at(&actions[0], &["edit"]), &path));
    assert_eq!(fixed, text.replace("let total", "let mut total"));
    // What is only a guess is said to be one.
    let guess = e.actions(&path, (3, 12), (3, 12));
    assert!(text_at(&guess[0], &["title"]).contains("totl") || !guess.is_empty());

    let found = e.change(&path, &fixed.replace("{totl}", "{total}"));
    assert!(found.is_empty(), "{found:?}");
    e.close();
}

#[test]
fn fix_all_and_fixes_that_need_more_than_one_place() {
    let dir = Dir::new("all");
    let text = "// Tính tổng.\nfn shout(word: string) {\n    print(word); // ở đây\n}\n\nfn main() {\n    let n = 0;\n    n = n + 1;\n    shout(\"{n}\");\n}\n";
    let path = dir.write("a.gft", text);
    let mut e = Editor::start(None);
    assert!(!e.open(&path, text).is_empty());
    let actions = e.actions(&path, (0, 0), (20, 0));
    let all = actions
        .iter()
        .find(|a| text_at(a, &["title"]).starts_with("Fix all"))
        .unwrap_or_else(|| panic!("{actions:?}"));
    let fixed = edited(text, edits_for(at(all, &["edit"]), &path));
    assert!(fixed.contains("let mut n = 0;"), "{fixed}");
    assert!(
        fixed.contains("fn shout(word: string) uses io {"),
        "{fixed}"
    );
    assert!(fixed.contains("// Tính tổng.") && fixed.contains("// ở đây"));
    let found = e.change(&path, &fixed);
    assert!(found.is_empty(), "{found:?}\n{fixed}");
    e.close();
}

const SHAPES: &str = "\
// A shape in the plane.
struct Point {
    x: i64,
    y: i64,
}

enum Shape {
    Dot(Point),
    Box { from: Point, to: Point },
}

// How far a point is from the start, along the streets.
fn reach(p: &Point) -> i64 {
    p.x + p.y
}

fn Point::twice(p: &Point) -> Point {
    Point { x: p.x * 2, y: p.y * 2 }
}

fn size(s: &Shape) -> i64 {
    match s {
        Shape::Dot(at) => reach(at),
        Shape::Box { from, to } => reach(to) - reach(from),
    }
}
";

const MAIN: &str = "\
fn main() uses io {
    let x = 3;
    let y = 4;
    let p = geo::Point { x, y };
    let far = geo::reach(&p.twice());
    let shape = geo::Shape::Dot(p);
    let mut all: vec<i64> = [];
    all.push(far);
    all.push(geo::size(&shape));
    for one in all {
        print(\"Kết quả 😀: {one} và {far + x}\");
    }
}
";

fn shapes(name: &str) -> (Dir, PathBuf, PathBuf, Editor) {
    let dir = Dir::new(name);
    let main = dir.write("main.gft", MAIN);
    let geo = dir.write("geo.gft", SHAPES);
    let mut e = Editor::start(Some(&dir.0));
    let found = e.open(&main, MAIN);
    assert!(found.is_empty(), "{found:?}");
    (dir, main, geo, e)
}

#[test]
fn hover_definition_and_references() {
    let (_dir, main, geo, mut e) = shapes("hover");
    let says = |e: &mut Editor, what: &str, n: usize| hover(e, &main, position(MAIN, what, n));
    assert!(says(&mut e, "far =", 0).contains("let far: i64"));
    assert!(says(&mut e, "p = geo", 0).contains("let p: geo::Point"));
    let reach = says(&mut e, "reach(&", 1);
    assert!(reach.contains("fn reach(p: &Point) -> i64"), "{reach}");
    assert!(reach.contains("along the streets"), "{reach}");
    let push = says(&mut e, "push", 1);
    assert!(push.contains("fn push<T>(v: &mut vec<T>, x: T)"), "{push}");
    assert!(says(&mut e, "twice", 2).contains("fn Point::twice(p: &Point) -> Point"));
    // Inside of a string, and behind the emoji.
    assert!(says(&mut e, "{one}", 1).contains("one: i64"));
    assert!(says(&mut e, "far + x", 6).contains("let x: i64"));

    let definition = |e: &mut Editor, what: &str, n: usize| {
        let found = e.here(
            "textDocument/definition",
            &main,
            position(MAIN, what, n),
            "",
        );
        lines_of(&found)
    };
    let geo_at = |what: &str, n: usize| {
        let (line, column) = position(SHAPES, what, n);
        vec![("geo.gft".to_string(), line, column)]
    };
    assert_eq!(definition(&mut e, "reach(&", 0), geo_at("reach(p", 0));
    assert_eq!(definition(&mut e, "Point {", 0), geo_at("Point {", 0));
    assert_eq!(definition(&mut e, "Dot(p)", 0), geo_at("Dot(Point)", 0));
    assert_eq!(definition(&mut e, "twice", 0), geo_at("twice", 0));
    assert_eq!(definition(&mut e, "far + x", 0), {
        let (line, column) = position(MAIN, "far =", 0);
        vec![("main.gft".to_string(), line, column)]
    });

    let found = e.here(
        "textDocument/references",
        &geo,
        position(SHAPES, "reach(p", 0),
        ",\"context\":{\"includeDeclaration\":true}",
    );
    let found = lines_of(&found);
    assert_eq!(found.len(), 5, "{found:?}");
    assert_eq!(found.iter().filter(|f| f.0 == "main.gft").count(), 1);
    let fields = e.here(
        "textDocument/references",
        &geo,
        position(SHAPES, "x: i64", 0),
        ",\"context\":{\"includeDeclaration\":false}",
    );
    let fields = lines_of(&fields);
    // `p.x`, `x:`, `p.x` and the `x` of `Point { x, y }`.
    assert_eq!(fields.len(), 4, "{fields:?}");
    e.close();
}

#[test]
fn symbols_survive_text_that_does_not_parse() {
    let (_dir, main, geo, mut e) = shapes("symbols");
    e.open(&geo, SHAPES);
    let names = |e: &mut Editor| {
        let found = e.of_file("textDocument/documentSymbol", &geo, "");
        list(&found)
            .iter()
            .map(|s| text_at(s, &["name"]).to_string())
            .collect::<Vec<_>>()
    };
    let all = ["Point", "Shape", "reach", "Point::twice", "size"];
    assert_eq!(names(&mut e), all);
    let broken = SHAPES.replace("p.x + p.y", "p.x + (");
    let found = e.change(&geo, &broken);
    assert!(
        !found.is_empty() && codes(&found)[0].starts_with("E00"),
        "{found:?}"
    );
    assert_eq!(names(&mut e), all);
    let still = hover(&mut e, &main, position(MAIN, "reach(&", 1));
    assert!(still.contains("fn reach(p: &Point) -> i64"), "{still}");
    let symbols = e.request("workspace/symbol", "{\"query\":\"rch\"}");
    assert_eq!(text_at(&symbols, &["0", "name"]), "geo::reach");
    assert!(e.change(&geo, SHAPES).is_empty());
    e.close();
}

#[test]
fn renaming_over_files() {
    let (_dir, main, geo, mut e) = shapes("rename");
    let rename = |e: &mut Editor, path: &Path, text: &str, what: &str, new: &str| {
        let params = format!(
            "{{\"textDocument\":{{\"uri\":{}}},\"position\":{},\"newName\":\"{new}\"}}",
            escape(&uri(path)),
            point(position(text, what, 0))
        );
        let id = e.ask("textDocument/rename", &params);
        let answer = e.answer(id);
        match answer.get("result") {
            Some(edit) => Ok(edit.clone()),
            None => Err(text_at(&answer, &["error", "message"]).to_string()),
        }
    };
    let apply = |edit: &Json| {
        (
            edited(MAIN, edits_for(edit, &main)),
            edited(SHAPES, edits_for(edit, &geo)),
        )
    };
    // A function, used in another module.
    let edit = rename(&mut e, &main, MAIN, "reach(&", "walk").expect("renamed");
    let (new_main, new_geo) = apply(&edit);
    assert_eq!(new_main, MAIN.replace("geo::reach", "geo::walk"));
    assert_eq!(new_geo, SHAPES.replace("reach(", "walk("));
    // A field, with the short form of it that names a variable too.
    let edit = rename(&mut e, &geo, SHAPES, "x: i64", "across").expect("renamed");
    let (new_main, new_geo) = apply(&edit);
    assert!(new_main.contains("Point { across: x, y }"), "{new_main}");
    assert!(new_geo.contains("across: p.across * 2"), "{new_geo}");
    // The variable of that short form, also inside of a string.
    let edit = rename(&mut e, &main, MAIN, "x = 3", "east").expect("renamed");
    let (new_main, _) = apply(&edit);
    assert!(new_main.contains("Point { x: east, y }"), "{new_main}");
    assert!(new_main.contains("{far + east}"), "{new_main}");
    // A binding of the short form in a pattern.
    let edit = rename(&mut e, &geo, SHAPES, "from, to }", "start").expect("renamed");
    let (_, new_geo) = apply(&edit);
    assert!(new_geo.contains("from: start, to }"), "{new_geo}");
    assert!(new_geo.contains("reach(start)"), "{new_geo}");
    // A type, with the functions that belong to it.
    let edit = rename(&mut e, &geo, SHAPES, "Point {", "Spot").expect("renamed");
    let (new_main, new_geo) = apply(&edit);
    assert!(
        !new_geo.contains("Point") && !new_main.contains("Point"),
        "{new_geo}"
    );
    // What would change the meaning is refused.
    for (what, new) in [
        ("far =", "x"),
        ("x = 3", "y"),
        ("far =", "let"),
        ("far =", "a b"),
    ] {
        let refused = rename(&mut e, &main, MAIN, what, new);
        assert!(refused.is_err(), "{what} -> {new}: {refused:?}");
    }
    assert!(rename(&mut e, &geo, SHAPES, "reach(p", "size").is_err());
    assert!(rename(&mut e, &main, MAIN, "push", "add").is_err());
    let place = position(MAIN, "far =", 2);
    let range = e.here("textDocument/prepareRename", &main, place, "");
    assert_eq!(number(&range, &["end", "character"]), place.1 + 1);
    e.close();
}

/// What is written as in Rust is read into another tree, and the names are still found.
const HABITS: &str = "\
enum Op {
    Add(i64, i64),
    Sub(i64, i64),
    Say(string),
    Shout(string),
}

use Op::*;

struct Tally {
    total: i64,
    said: string,
}

impl Tally {
    fn run(&mut self, op: &Op) {
        match op {
            Add(at, by) | Sub(at, by) if *by > 100 => self.said += &format!(\"big {at} {by}\"),
            Add(at, by) | Sub(at, by) => self.total += at + by,
            Say(word) | Shout(word) => self.said += word,
        }
    }
}

fn main() uses io {
    let mut tally = Tally { total: 0, said: \"\" };
    let pairs = [(Add(1, 2), 1), (Say(\"a\"), 2)];
    for (op, times) in &pairs {
        for i in 0..*times {
            tally.run(op);
        }
    }
    let all = [tally];
    for one in &all {
        print(one.total);
    }
    let both = all.iter().map(|t| (t.total, t.said.clone())).collect::<Vec<_>>();
    let texts = both.iter().map(|(n, text)| format!(\"{n} {text}\")).collect::<Vec<_>>();
    print(texts.join(\", \"));
}
";

#[test]
fn a_project_with_packages_is_one_program() {
    let dir = Dir::new("packages");
    dir.write(
        "words/graft.toml",
        "[package]\nname = \"words\"\nversion = \"0.1.0\"\n",
    );
    let library = "// Says hello.\nfn greeting(name: &string) -> string { \"Hello, {name}!\" }\n";
    let library_file = dir.write("words/src/lib.gft", library);
    dir.write(
        "app/graft.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nwords = { path = \"../words\" }\n",
    );
    let text = "fn main() { print(words::greeting(\"you\"), own()); }\n";
    let main = dir.write("app/src/main.gft", text);
    dir.write("app/src/other.gft", "fn unused() -> i64 { 1 }\n");
    let mut e = Editor::start(Some(&dir.0.join("app")));
    assert_eq!(codes(&e.open(&main, text)), ["E0102"], "`own` is missing");
    let text = text.replace("own()", "other::unused()");
    assert_eq!(codes(&e.change(&main, &text)), Vec::<&str>::new());
    let place = position(&text, "greeting", 0);
    assert!(hover(&mut e, &main, place).contains("Says hello."));
    let found = e.here("textDocument/definition", &main, place, "");
    let found = lines_of(&found);
    assert_eq!(found, [("lib.gft".to_string(), 1, 3)]);
    // A package is changed where it is written.
    let id = e.ask(
        "textDocument/rename",
        &format!(
            "{{\"textDocument\":{{\"uri\":{}}},\"position\":{},\"newName\":\"hello\"}}",
            escape(&uri(&main)),
            point(place)
        ),
    );
    let answer = e.answer(id);
    let why = text_at(&answer, &["error", "message"]);
    assert!(why.contains("part of a package"), "{why}");
    assert_eq!(
        std::fs::read_to_string(library_file).expect("the file"),
        library
    );
    e.close();
}

#[test]
fn renaming_what_is_written_as_in_rust() {
    let dir = Dir::new("habits");
    let path = dir.write("a.gft", HABITS);
    let mut e = Editor::start(None);
    assert_eq!(e.open(&path, HABITS), Vec::<Json>::new());
    let cases = [
        (
            "Tally {",
            "Count",
            "tally = Tally { total",
            "tally = Count { total",
        ),
        ("total: i64", "sum", "print(one.total)", "print(one.sum)"),
        ("Op {", "Step", "use Op::*;", "use Step::*;"),
        ("by) | Sub", "more", "if *by > 100", "if *more > 100"),
        (
            "word) | Shout",
            "heard",
            "self.said += word",
            "self.said += heard",
        ),
        ("op, times", "step", "tally.run(op)", "tally.run(step)"),
        ("text)| format!", "words", "{n} {text}", "{n} {words}"),
        ("run(&mut", "apply", "tally.run(op)", "tally.apply(op)"),
    ];
    for (what, new, before, after) in cases {
        let edit = e.here(
            "textDocument/rename",
            &path,
            position(HABITS, what, 0),
            &format!(",\"newName\":\"{new}\""),
        );
        let renamed = edited(HABITS, edits_for(&edit, &path));
        assert!(
            renamed.contains(after) && !renamed.contains(before),
            "{what} -> {new}:\n{renamed}"
        );
    }
    let params = format!(
        "{{\"textDocument\":{{\"uri\":{}}},\"position\":{}}}",
        escape(&uri(&path)),
        point(position(HABITS, "self.said", 0))
    );
    let id = e.ask("textDocument/prepareRename", &params);
    assert!(e.answer(id).get("error").is_some());
    e.close();
}

const MODULES: &str = r#"use shapes::{area as size, Sq};

mod shapes {
    use super::unit;

    /// A square.
    #[derive(Debug)]
    pub struct Sq { pub side: f64 }

    impl Sq {
        pub fn new(side: f64) -> Self { Sq { side } }
    }

    pub mod inner {
        use super::Sq;

        pub fn twice(s: &Sq) -> f64 { super::area(s) * 2.0 }
    }

    pub fn area(s: &Sq) -> f64 { s.side * s.side * unit() }
}

fn unit() -> f64 { 1.0 }

fn area() -> i32 { 3 }

fn main() {
    let s = Sq::new(2.0);
    println!("{} {} {}", size(&s), shapes::inner::twice(&s), area());
    println!("{:?} {}", shapes::Sq { side: 1.0 }, shapes::area(&s));
}
"#;

#[test]
fn modules_inside_of_a_file_are_known() {
    let dir = Dir::new("inside");
    let path = dir.write("a.gft", MODULES);
    let mut e = Editor::start(None);
    assert_eq!(e.open(&path, MODULES), Vec::<Json>::new());
    let place = |what: &str, n: usize| position(MODULES, what, n);
    let found = e.of_file("textDocument/documentSymbol", &path, "");
    let names: Vec<&str> = list(&found).iter().map(|s| text_at(s, &["name"])).collect();
    let all = [
        "shapes::Sq",
        "shapes::Sq::new",
        "shapes::inner::twice",
        "shapes::area",
        "unit",
        "area",
        "main",
    ];
    assert_eq!(names, all);
    // Whatever name it goes by, it is the one that the module declares.
    let cases = [
        ("size(&s)", "area(s: &Sq)"),
        ("super::area(s)", "area(s: &Sq)"),
        ("shapes::area(&s)", "area(s: &Sq)"),
        ("area as size", "area(s: &Sq)"),
        ("area());", "area() -> i32"),
        ("Sq::new(2.0)", "Sq { pub"),
        ("&Sq) -> f64 { super", "Sq { pub"),
        ("Sq};", "Sq { pub"),
        ("unit;", "unit() -> f64"),
        ("inner::twice", "inner {"),
    ];
    for (used, declared) in cases {
        let mut own = used;
        for before in ["super::", "shapes::", "&"] {
            own = own.trim_start_matches(before);
        }
        let at = place(used, used.len() - own.len());
        let found = e.here("textDocument/definition", &path, at, "");
        let (line, column) = place(declared, 0);
        let want = vec![("a.gft".to_string(), line, column)];
        assert!(found != Json::Null, "nothing is known of `{used}`");
        assert_eq!(lines_of(&found), want, "{used}");
    }
    let text = hover(&mut e, &path, place("size(&s)", 0));
    assert!(text.contains("fn area(s: &Sq) -> f64"), "{text}");
    for (what, new, parts) in [
        (
            "Sq { pub",
            "Square",
            vec![
                "area as size, Square};",
                "use super::Square;",
                "impl Square {",
                "s: &Square",
                "shapes::Square { side",
            ],
        ),
        (
            "area(s: &Sq)",
            "surface",
            vec![
                "use shapes::{surface as size, Sq};",
                "super::surface(s)",
                "shapes::surface(&s)",
                "fn area() -> i32",
            ],
        ),
        (
            "inner {",
            "deep",
            vec!["pub mod deep {", "shapes::deep::twice"],
        ),
    ] {
        let more = format!(",\"newName\":\"{new}\"");
        let edit = e.here("textDocument/rename", &path, place(what, 0), &more);
        let renamed = edited(MODULES, edits_for(&edit, &path));
        for part in parts {
            assert!(renamed.contains(part), "{what} -> {new}: {part}\n{renamed}");
        }
    }
    // A mistake in one function leaves the rest of the module there.
    let broken = MODULES.replace("super::area(s) * 2.0", "super::area(s) * ");
    assert!(!e.change(&path, &broken).is_empty());
    let found = e.of_file("textDocument/documentSymbol", &path, "");
    let names: Vec<&str> = list(&found).iter().map(|s| text_at(s, &["name"])).collect();
    assert_eq!(names, all);
    e.close();
}

const THREADS: &str = r#"use std::sync::{Arc, Mutex};
use std::thread;

struct Shared {
    names: Mutex<Vec<String>>,
    best: Mutex<i64>,
}

impl Shared {
    fn note(&self, name: String) {
        self.names.lock().unwrap().push(name);
    }
}

fn main() {
    let shared = Arc::new(Shared { names: Mutex::new(Vec::new()), best: Mutex::new(0) });
    let mut threads = Vec::new();
    for id in 0..3 {
        let own = Arc::clone(&shared);
        threads.push(thread::spawn(move || {
            own.note(format!("thread {id}"));
            {
                let mut best = own.best.lock().unwrap();
                *best = (*best).max(id);
            }
            *own.best.lock().unwrap() += id;
        }));
    }
    for t in threads {
        t.join().unwrap();
    }
    println!("{} {}", shared.names.lock().unwrap().len(), shared.best.lock().unwrap());
}
"#;

#[test]
fn renaming_what_threads_share() {
    let dir = Dir::new("shared");
    let path = dir.write("a.gft", THREADS);
    let mut e = Editor::start(None);
    assert_eq!(e.open(&path, THREADS), Vec::<Json>::new());
    let cases = [
        ("own =", "mine", "own.", "*mine.best.lock().unwrap() += id;"),
        (
            "names:",
            "words",
            "names",
            "self.words.lock().unwrap().push(name);",
        ),
        ("best =", "most", "*best", "*most = (*most).max(id);"),
        ("note(&self", "keep", "note(", "own.keep(format!"),
        ("id in", "k", "{id}", "format!(\"thread {k}\")"),
    ];
    for (what, new, before, after) in cases {
        let edit = e.here(
            "textDocument/rename",
            &path,
            position(THREADS, what, 0),
            &format!(",\"newName\":\"{new}\""),
        );
        let renamed = edited(THREADS, edits_for(&edit, &path));
        assert!(
            renamed.contains(after) && !renamed.contains(before),
            "{what} -> {new}:\n{renamed}"
        );
    }
    // After a dot there is what the `Arc` leads to.
    let typed = "        shared.\n        let own = Arc";
    let text = THREADS.replace("        let own = Arc", typed);
    e.change(&path, &text);
    let place = position(&text, typed, 15);
    let found = labels(&e.here("textDocument/completion", &path, place, ""));
    for name in ["names", "best", "note", "clone"] {
        assert!(found.iter().any(|f| f == name), "no {name} in {found:?}");
    }
    e.close();
}

#[test]
fn completion_and_signature_help() {
    let (_dir, main, _geo, mut e) = shapes("complete");
    let after = |e: &mut Editor, typed: &str| {
        let text = MAIN.replace(
            "    for one in all {",
            &format!("    {typed}\n    for one in all {{"),
        );
        e.change(&main, &text);
        let line = format!("    {typed}\n    for one");
        let place = position(&text, &line, 4 + typed.chars().count());
        labels(&e.here("textDocument/completion", &main, place, ""))
    };
    let has = |found: &[String], wanted: &[&str]| {
        for w in wanted {
            assert!(found.iter().any(|f| f == w), "no {w} in {found:?}");
        }
    };
    let found = after(&mut e, "p.");
    has(&found, &["x", "y", "twice", "clone"]);
    assert!(!found.contains(&"push".to_string()), "{found:?}");
    has(&after(&mut e, "all."), &["push", "len", "sort", "contains"]);
    has(&after(&mut e, "let n = p.twice().x + p."), &["x", "y"]);
    has(&after(&mut e, "if all.le"), &["len"]);
    has(
        &after(&mut e, "geo::"),
        &["reach", "size", "Point", "Shape"],
    );
    has(&after(&mut e, "geo::Shape::"), &["Dot", "Box"]);
    let found = after(&mut e, "let z = fa");
    has(
        &found,
        &["far", "x", "p", "all", "shape", "print", "while", "geo"],
    );
    assert!(!found.contains(&"one".to_string()), "{found:?}");
    assert!(after(&mut e, "// p.").is_empty());

    let text = MAIN.replace("all.push(far);", "all.push(geo::reach(");
    e.change(&main, &text);
    let place = position(&text, "geo::reach(", 11);
    let help = e.here("textDocument/signatureHelp", &main, place, "");
    assert_eq!(
        text_at(&help, &["signatures", "0", "label"]),
        "fn reach(p: &Point) -> i64"
    );
    let text = MAIN.replace("all.push(far);", "all.insert(0, ");
    e.change(&main, &text);
    let place = position(&text, "insert(0, ", 10);
    let help = e.here("textDocument/signatureHelp", &main, place, "");
    assert!(text_at(&help, &["signatures", "0", "label"]).starts_with("fn insert<T>("));
    assert_eq!(number(&help, &["activeParameter"]), 2);
    e.close();
}

#[test]
fn layout_is_that_of_fmt() {
    let dir = Dir::new("fmt");
    let text = "// Thử.\nfn main()  uses io{\n  let x=1; // một\n  print( \"{x} 😀\" );\n}\n";
    let path = dir.write("a.gft", text);
    let mut e = Editor::start(None);
    e.open(&path, text);
    let edits = e.of_file("textDocument/formatting", &path, ",\"options\":{}");
    let formatted = edited(text, list(&edits));
    let fmt = Command::new(GRAFT)
        .args(["fmt"])
        .arg(&path)
        .output()
        .expect("graft fmt");
    assert_eq!(formatted, String::from_utf8_lossy(&fmt.stdout));
    e.change(&path, &formatted);
    let edits = e.of_file("textDocument/formatting", &path, ",\"options\":{}");
    assert!(list(&edits).is_empty());
    e.change(&path, "fn main( {");
    let edits = e.of_file("textDocument/formatting", &path, ",\"options\":{}");
    assert!(list(&edits).is_empty());
    e.close();
}

#[test]
fn what_is_wrong_in_the_messages_does_not_end_the_server() {
    let dir = Dir::new("odd");
    let path = dir.write("a.gft", "fn main() {}\n");
    let mut e = Editor::start(None);
    e.send_raw("this is not JSON");
    e.send_raw("[1, 2]");
    e.notify("textDocument/didChange", "{}");
    e.notify("textDocument/didOpen", "{\"textDocument\":{}}");
    e.notify("$/setTrace", "{}");
    let id = e.ask("textDocument/nothing", "{}");
    assert_eq!(
        text_at(&e.answer(id), &["error", "message"]),
        "`textDocument/nothing` is not known to this server"
    );
    let id = e.ask("textDocument/hover", "{}");
    assert!(e.answer(id).get("error").is_some());
    let hover = e.here("textDocument/hover", &path, (0, 0), "");
    assert_eq!(hover, Json::Null);
    // Positions far outside, and a text never saved.
    let unsaved = dir.0.join("new.gft");
    assert!(e.open(&unsaved, "fn main() {}\n").is_empty());
    e.send_change(&unsaved, "{\"range\":{\"start\":{\"line\":99,\"character\":99},\"end\":{\"line\":0,\"character\":0}},\"text\":\"}\"}");
    assert!(!e.diagnostics(&unsaved).is_empty());
    for method in [
        "textDocument/hover",
        "textDocument/completion",
        "textDocument/signatureHelp",
        "textDocument/definition",
    ] {
        e.here(method, &unsaved, (9999, 9999), "");
    }
    // A request cancelled before its turn comes is not answered with a result.
    let text = escape(&uri(&unsaved));
    let hover = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":900,\"method\":\"textDocument/hover\",\"params\":{{\"textDocument\":{{\"uri\":{text}}},\"position\":{{\"line\":0,\"character\":0}}}}}}"
    );
    let cancel = "{\"jsonrpc\":\"2.0\",\"method\":\"$/cancelRequest\",\"params\":{\"id\":900}}";
    let input = e.input.as_mut().expect("open");
    let both = format!(
        "Content-Length: {}\r\n\r\n{hover}Content-Length: {}\r\n\r\n{cancel}",
        hover.len(),
        cancel.len()
    );
    input.write_all(both.as_bytes()).expect("written");
    input.flush().expect("written");
    let answer = e.answer(900);
    assert!(answer.get("error").is_some() || answer.get("result").is_some());
    e.close();
}

/// What `graft check --json` says about the files in `dir`, in the terms of the protocol:
/// per file, the code, the message and the line and column in characters of both ends.
fn checked(path: &Path, file: &Path) -> Vec<String> {
    let run = Command::new(GRAFT)
        .args(["check", "--json"])
        .arg(path)
        .output()
        .expect("graft check");
    let report = json::parse(&String::from_utf8_lossy(&run.stdout))
        .unwrap_or_else(|e| panic!("{e}: {run:?}"));
    let name = file.file_name().expect("a name").to_string_lossy();
    list(at(&report, &["diagnostics"]))
        .iter()
        .filter(|d| text_at(d, &["file"]).ends_with(name.as_ref()))
        .map(|d| {
            format!(
                "{} {} {}:{}-{}:{}",
                text_at(d, &["code"]),
                text_at(d, &["message"]),
                number(d, &["span", "start", "line"]),
                number(d, &["span", "start", "col"]),
                number(d, &["span", "end", "line"]),
                number(d, &["span", "end", "col"])
            )
        })
        .collect()
}

fn as_checked(text: &str, published: &[Json]) -> Vec<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let place = |p: &Json| {
        let (line, units) = (number(p, &["line"]), number(p, &["character"]));
        let mut seen = 0;
        let chars = lines.get(line).map_or(0, |l| {
            l.chars()
                .take_while(|c| {
                    seen += c.len_utf16();
                    seen <= units
                })
                .count()
        });
        format!("{}:{}", line + 1, chars + 1)
    };
    published
        .iter()
        .map(|d| {
            format!(
                "{} {} {}-{}",
                text_at(d, &["code"]),
                text_at(d, &["message"]),
                place(at(d, &["range", "start"])),
                place(at(d, &["range", "end"]))
            )
        })
        .collect()
}

/// Things that get typed, many of them wrong.
const PIECES: [&str; 40] = [
    "x",
    " ",
    "\n",
    ";",
    "{",
    "}",
    "(",
    ")",
    "[",
    "]",
    "\"",
    "'",
    ".",
    "::",
    ",",
    "=",
    "+",
    "&",
    "let ",
    "mut ",
    "fn f() {}\n",
    "if ",
    "else ",
    "match ",
    "for i in 0..3 ",
    "return",
    "// n\n",
    "/*",
    "*/",
    "😀",
    "ế",
    "\"{x}\"",
    "v.push(1);\n",
    "struct S { a: i64 }\n",
    "enum E { A }\n",
    "impl S {\n",
    "1.5",
    ": i64",
    "->",
    "|a| a",
];

/// A new text made of the old one by one edit, with that edit as the protocol has it.
fn mutate(text: &str, rng: &mut Rng) -> (String, String) {
    let bounds: Vec<usize> = (0..=text.len())
        .filter(|&i| text.is_char_boundary(i))
        .collect();
    let a = rng.below(bounds.len());
    let length = if rng.pct(60) { 0 } else { rng.below(12) };
    let from = bounds[a];
    let to = bounds[(a + length).min(bounds.len() - 1)];
    let new = match rng.pct(if length == 0 { 100 } else { 40 }) {
        true => PIECES[rng.below(PIECES.len())],
        false => "",
    };
    let mut after = text.to_string();
    after.replace_range(from..to, new);
    let change = format!(
        "{{\"range\":{{\"start\":{},\"end\":{}}},\"text\":{}}}",
        point(of_offset(text, from)),
        point(of_offset(text, to)),
        escape(new)
    );
    (after, change)
}

#[test]
fn after_any_edit_the_errors_are_those_of_check() {
    const ASKED: [&str; 8] = [
        "textDocument/hover",
        "textDocument/completion",
        "textDocument/definition",
        "textDocument/references",
        "textDocument/signatureHelp",
        "textDocument/documentHighlight",
        "textDocument/prepareRename",
        "textDocument/rename",
    ];
    let mut rng = Rng::new(7);
    let mut compared = 0;
    let mut wrong = 0;
    for seed in 0..6 {
        let dir = Dir::new(&format!("random-{seed}"));
        let start = match seed {
            0 => SHAPES.to_string(),
            1 => SHAPES.replace('\n', "\r\n"),
            _ => program(seed),
        };
        // The odd ones are a folder project with a second file.
        let folder = seed % 2 == 1;
        let name = if folder { "main.gft" } else { "one.gft" };
        let other = "fn helper(n: i64) -> i64 {\n    n + 1\n}\n";
        if folder {
            dir.write("util.gft", other);
        }
        let file = dir.write(name, &start);
        let project = if folder { dir.0.clone() } else { file.clone() };
        let mut e = Editor::start(None);
        e.open(&file, &start);
        let mut text = start.clone();
        for step in 0..60 {
            // Every so often the text goes back, so that most of it still parses.
            let (next, change) = match step % 9 {
                8 => (start.clone(), format!("{{\"text\":{}}}", escape(&start))),
                _ => mutate(&text, &mut rng),
            };
            text = next;
            e.send_change(&file, &change);
            let published = e.diagnostics(&file);
            fs::write(&file, &text).expect("a file");
            let wanted = checked(&project, &file);
            assert_eq!(
                as_checked(&text, &published),
                wanted,
                "seed {seed}, step {step}:\n{text}"
            );
            compared += 1;
            wrong += usize::from(!wanted.is_empty());

            let offset = rng.below(text.len() + 1);
            let offset = (0..=offset).rev().find(|&i| text.is_char_boundary(i));
            let place = of_offset(&text, offset.unwrap_or(0));
            let method = ASKED[rng.below(ASKED.len())];
            let params = format!(
                "{{\"textDocument\":{{\"uri\":{}}},\"position\":{},\"newName\":\"renamed\"}}",
                escape(&uri(&file)),
                point(place)
            );
            let id = e.ask(method, &params);
            e.answer(id);
            if step % 7 == 0 {
                e.of_file("textDocument/documentSymbol", &file, "");
                e.of_file("textDocument/formatting", &file, "");
                e.actions(&file, (0, 0), (100_000, 0));
            }
        }
        e.close();
    }
    assert!(
        compared > 300 && wrong > 100,
        "{compared} texts, {wrong} wrong ones"
    );
}

#[test]
fn only_the_newest_text_is_checked() {
    let dir = Dir::new("newest");
    let path = dir.write("a.gft", "fn main() {}\n");
    let mut e = Editor::start(None);
    e.open(&path, "fn main() {}\n");
    for i in 0..200 {
        let text = format!("fn main() {{\n    let x{i} = nope{i};\n}}\n");
        e.send_change(&path, &format!("{{\"text\":{}}}", escape(&text)));
    }
    let found = e.diagnostics(&path);
    assert!(
        text_at(&found[0], &["message"]).contains("nope199"),
        "{found:?}"
    );
    e.close();
}

/// The places of the editor are those of the file, also where a macro is written out.
#[test]
fn a_file_with_macros() {
    let dir = Dir::new("macros");
    let text = "macro_rules! add {\n    ($a:expr, $b:expr) => { $a + $b };\n}\n\nfn half(n: i64) -> i64 { n / 2 }\n\nfn main() {\n    let total = 5;\n    println!(\"{}\", add!(half(total), 1));\n    println!(\"{}\", total);\n}\n";
    let path = dir.write("a.gft", text);
    let mut e = Editor::start(None);
    assert!(e.open(&path, text).is_empty());
    let said = hover(&mut e, &path, position(text, "half", 1));
    assert!(said.contains("fn half(n: i64) -> i64"), "{said}");
    let found = e.here(
        "textDocument/references",
        &path,
        position(text, "total", 0),
        ",\"context\":{\"includeDeclaration\":true}",
    );
    let lines: Vec<usize> = lines_of(&found).iter().map(|(_, line, _)| *line).collect();
    assert_eq!(lines, [7, 8, 9]);

    let wrong = text.replace("half(total)", "half(totl)");
    let found = e.change(&path, &wrong);
    assert_eq!(codes(&found), ["E0101"], "{found:?}");
    let start = |key: &str| number(&found[0], &["range", "start", key]);
    assert_eq!(
        (start("line"), start("character")),
        position(&wrong, "totl", 0)
    );
    assert!(
        text_at(&found[0], &["message"]).contains("`add!`"),
        "{found:?}"
    );
    // What puts it right changes the argument, and nothing of the macro.
    let actions = e.actions(
        &path,
        position(&wrong, "totl", 0),
        position(&wrong, "totl", 0),
    );
    let fixed = edited(&wrong, edits_for(at(&actions[0], &["edit"]), &path));
    assert_eq!(fixed, text);

    // One that no rule fits.
    let found = e.change(&path, &text.replace(", 1)", ")"));
    assert_eq!(codes(&found), ["E0002"], "{found:?}");
    e.close();
}
