//! `graft mcp`: the compiler as a server of the Model Context Protocol, over standard input
//! and output, so that an assistant can read about Graft, check, run and test programs without
//! knowing any command. A message is one line of JSON-RPC.

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::Duration;

use crate::diag::Diagnostic;
use crate::guide;
use crate::json::{self, escape, Json};
use crate::repair::{repair, understand};
use crate::runner::{self, Input};
use crate::session::{BuildError, OpenError, Session};
use crate::testing::{self, Scratch, TestError};

/// The versions of the protocol in which all that is used here is the same.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str =
    "Graft is a compiled language for programs on the command line. It reads \
most of ordinary Rust and builds in milliseconds. Call graft_guide once before writing Graft. \
graft_run takes a program as text, so small programs need no files.";

/// How long a program may run, in milliseconds, if the caller says nothing, and at most.
const USUAL_LIMIT: usize = 10_000;
const LONGEST: usize = 120_000;
/// How much of what a program prints is given back.
const OUTPUT_BYTES: usize = 64 << 10;

const TOOLS: &str = r#"{"tools":[
{"name":"graft_guide","description":"The language Graft on one page, for who knows Rust. With a topic, one part of the reference; `list` names the topics; `examples` lists complete programs, and `examples <name>` gives one.",
 "inputSchema":{"type":"object","properties":{"topic":{"type":"string"}}},
 "annotations":{"readOnlyHint":true}},
{"name":"graft_check","description":"Looks for errors in a Graft program, given as text or as the path of a file or a project folder. With fix, errors with one sensible repair are repaired: in the files for a path, in the answer for a text.",
 "inputSchema":{"type":"object","properties":{"source":{"type":"string","description":"the text of a program"},"path":{"type":"string","description":"a .gft file or a folder"},"fix":{"type":"boolean"}}}},
{"name":"graft_run","description":"Compiles a Graft program and runs it. Gives what it prints and its exit code.",
 "inputSchema":{"type":"object","properties":{"source":{"type":"string","description":"the text of a program"},"path":{"type":"string","description":"a .gft file or a folder"},"stdin":{"type":"string"},"args":{"type":"array","items":{"type":"string"}},"timeout_ms":{"type":"integer","description":"10000 if not given"}}}},
{"name":"graft_test","description":"Runs the functions of a Graft program whose names start with test_.",
 "inputSchema":{"type":"object","properties":{"source":{"type":"string","description":"the text of a program"},"path":{"type":"string","description":"a .gft file or a folder"},"filter":{"type":"string","description":"only tests with this in their name"}}}}
]}"#;

/// What a request is answered with: a result, or the number and the text of an error.
type Reply = Result<String, (i32, String)>;

/// Answers requests until the input ends.
pub fn serve(input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let answer = match json::parse(&line) {
            Ok(request) => respond(&request),
            Err(e) => Some(failure("null", -32700, &format!("this is no JSON: {e}"))),
        };
        if let Some(answer) = answer {
            writeln!(output, "{answer}")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn failure(id: &str, code: i32, message: &str) -> String {
    let message = escape(message);
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":{code},\"message\":{message}}}}}"
    )
}

/// The answer to one message, or nothing for a notification.
fn respond(request: &Json) -> Option<String> {
    let id = match request.get("id") {
        None => None,
        Some(Json::Num(n)) => Some(n.to_string()),
        Some(Json::Str(s)) => Some(escape(s)),
        Some(_) => return Some(failure("null", -32600, "an `id` is a number or a string")),
    };
    let Some(method) = request.get("method").and_then(Json::as_str) else {
        let id = id.as_deref().unwrap_or("null");
        return Some(failure(id, -32600, "a request needs a `method`"));
    };
    let id = id?;
    let params = request.get("params").unwrap_or(&Json::Null);
    Some(match answer(method, params) {
        Ok(result) => format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}"),
        Err((code, message)) => failure(&id, code, &message),
    })
}

fn answer(method: &str, params: &Json) -> Reply {
    match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Json::as_str);
            let version = asked
                .filter(|v| VERSIONS.contains(v))
                .unwrap_or(VERSIONS[0]);
            Ok(format!(
                "{{\"protocolVersion\":\"{version}\",\"capabilities\":{{\"tools\":{{}}}},\"serverInfo\":{{\"name\":\"graft\",\"title\":\"Graft\",\"version\":\"{}\"}},\"instructions\":{}}}",
                env!("CARGO_PKG_VERSION"),
                escape(INSTRUCTIONS)
            ))
        }
        "ping" => Ok("{}".to_string()),
        "tools/list" => Ok(TOOLS.replace('\n', "")),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Json::as_str)
                .unwrap_or_default();
            let given = params.get("arguments").unwrap_or(&Json::Null);
            let told = match name {
                "graft_guide" => topic(given),
                "graft_check" => check(given),
                "graft_run" => run(given),
                "graft_test" => test(given),
                _ => return Err((-32602, format!("there is no tool `{name}`"))),
            };
            let (text, is_error) = match told {
                Ok(text) => (text, false),
                Err(text) => (text, true),
            };
            Ok(format!(
                "{{\"content\":[{{\"type\":\"text\",\"text\":{}}}],\"isError\":{is_error}}}",
                escape(&text)
            ))
        }
        _ => Err((-32601, format!("there is no method `{method}`"))),
    }
}

// ---- the tools --------------------------------------------------------------

fn text_of<'a>(given: &'a Json, key: &str) -> Option<&'a str> {
    given.get(key).and_then(Json::as_str)
}

fn topic(given: &Json) -> Result<String, String> {
    let asked = text_of(given, "topic").unwrap_or_default();
    let words: Vec<&str> = asked.split_whitespace().collect();
    // A topic can have several words, the examples have a name.
    match words.as_slice() {
        ["examples", ..] => guide::answer(&words),
        [] => guide::answer(&[]),
        _ => guide::answer(&[asked]),
    }
}

fn listed(diags: &[Diagnostic]) -> String {
    let all: Vec<String> = diags.iter().map(Diagnostic::to_human).collect();
    all.join("\n")
}

/// The program that is meant, and whether it was given as text.
fn open(given: &Json) -> Result<(Session, bool), String> {
    match (text_of(given, "source"), text_of(given, "path")) {
        (Some(source), None) => Session::from_sources(&[("main.gft", source)])
            .map(|s| (s, true))
            .map_err(|diags| listed(&diags)),
        (None, Some(path)) => match Session::open(Path::new(path)) {
            Ok(session) => Ok((session, false)),
            Err(OpenError::Io(why)) => Err(why),
            Err(OpenError::Syntax(diags)) => Err(listed(&diags)),
        },
        _ => Err("give either `source`, the text of a program, or `path`".to_string()),
    }
}

fn check(given: &Json) -> Result<String, String> {
    let (mut session, is_text) = open(given)?;
    let before = session.diagnostics();
    if before.is_empty() {
        return Ok("no errors".to_string());
    }
    if given.get("fix") != Some(&Json::Bool(true)) {
        // What is plain does not keep it from running.
        let (is_right, _) = understand(&mut session);
        return match is_right {
            true => Ok(format!(
                "it runs as it is; with fix this is written down:\n{}",
                listed(&before)
            )),
            false => Err(listed(&before)),
        };
    }
    let mut told: Vec<String> = Vec::new();
    for f in repair(&mut session) {
        let at = &f.diagnostic;
        told.push(format!("fixed line {}: {}", at.start.line, f.description));
    }
    if is_text {
        for (_, text) in session.canonical_files() {
            told.push(format!("the program is now:\n{text}"));
        }
    } else {
        session.save()?;
    }
    let left = session.diagnostics();
    if left.is_empty() {
        return Ok(told.join("\n"));
    }
    told.push(listed(&left));
    Err(told.join("\n"))
}

/// The program with what is plain read as it is meant.
fn understood(given: &Json) -> Result<Session, String> {
    let (mut session, _) = open(given)?;
    let before = session.diagnostics();
    if !before.is_empty() && !understand(&mut session).0 {
        let left = session.diagnostics();
        return Err(listed(if left.is_empty() { &before } else { &left }));
    }
    Ok(session)
}

fn run(given: &Json) -> Result<String, String> {
    let mut session = understood(given)?;
    let scratch = Scratch::new("mcp")?;
    session.build(&scratch.exe).map_err(|e| match e {
        BuildError::Diagnostics(diags) => listed(&diags),
        BuildError::Failed(why) => why,
    })?;
    let args = given.get("args").and_then(Json::as_arr).unwrap_or_default();
    let input = Input {
        args: args
            .iter()
            .filter_map(Json::as_str)
            .map(String::from)
            .collect(),
        stdin: text_of(given, "stdin").unwrap_or_default().to_string(),
        folder: None,
    };
    let limit = given.get("timeout_ms").and_then(Json::as_usize);
    let limit = Duration::from_millis(limit.unwrap_or(USUAL_LIMIT).min(LONGEST) as u64);
    let report = runner::run(&scratch.exe, &input, limit, OUTPUT_BYTES)
        .map_err(|e| format!("it cannot be started: {e}"))?;
    let mut told = report.stdout;
    if !report.stderr.is_empty() {
        told.push_str(&format!("\n[standard error]\n{}", report.stderr));
    }
    if report.truncated {
        told.push_str("\n[it printed more than is shown here]");
    }
    match report.exit {
        Some(0) => Ok(told),
        Some(code) => Err(format!("{told}\n[exit code {code}]")),
        None => Err(format!("{told}\n[stopped after {} ms]", limit.as_millis())),
    }
}

fn test(given: &Json) -> Result<String, String> {
    let project = understood(given)?.into_project();
    let filter = text_of(given, "filter").unwrap_or_default();
    let outcomes = testing::run(project, filter).map_err(|e| match e {
        TestError::Diagnostics(diags) => listed(&diags),
        TestError::Failed(why) => why,
    })?;
    let told = testing::report_human(&outcomes);
    match outcomes.iter().any(|o| o.error.is_some()) {
        true => Err(told),
        false => Ok(told),
    }
}
