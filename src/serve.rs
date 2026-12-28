//! `graft serve`: a long-lived session that keeps the project tree and the
//! result of every check in memory, so one edit costs one function's worth of
//! work instead of a process start plus a whole-project parse and check.
//!
//! Protocol: one JSON object per line in, one JSON object per line out.
//!
//! | request                                   | reply (besides `"ok"`)                        |
//! |-------------------------------------------|-----------------------------------------------|
//! | `{"cmd":"open","path":"dir or file"}`     | `functions`, `errors`, `diagnostics`          |
//! | `{"cmd":"check"}`                         | same as `graft check`                         |
//! | `{"cmd":"patch","patch":[ops]}`           | `applied`, `rechecked`, `errors`, `diagnostics` |
//! | `{"cmd":"fix"}`                           | applies every fix the diagnostics are sure of until none is left: `fixed`, `errors`, `diagnostics` |
//! | `{"cmd":"tree","fn":"name"}`              | `nodes`: path, kind, value, hash, and `comments`, `end_comments` where there are some |
//! | `{"cmd":"print","fn":"name"}`             | `text`: canonical source of the function      |
//! | `{"cmd":"outline"}`                       | `files`, `functions`: id, name, kind (`fn`, `struct`, `enum`, `const`), file, line, lines, errors, duplicate |
//! | `{"cmd":"parse","text":"fn f() {}"}`      | `ok`, or `code`, `message`, `span` of the syntax error |
//! | `{"cmd":"build","out":"prog.exe"}`        | `bytes`, `regenerated`, or the diagnostics    |
//! | `{"cmd":"run","timeout_ms":5000}`         | builds, runs: `exit`, `stdout`, `timed_out`, or the diagnostics; `args` (a list) and `stdin` (a string) are optional |
//! | `{"cmd":"save"}`                          | writes the files that were changed, in canonical form: `files`, `written` |
//! | `{"cmd":"shutdown"}`                      |                                               |
//!
//! A patch is all or nothing, and so is `save`, which refuses when somebody else changed
//! one of the files meanwhile. Positions in diagnostics refer to the canonical form of
//! each file, which is what `save` writes. A function is named by its
//! name or, to reach the second of two with the same name, by position: `#3`
//! (also as the first part of a node path, `#3/body/0`). Every reply carries
//! `us`, the time the server spent on the request.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::ast::Category;
use crate::diag::{line_col, Diagnostic};
use crate::json::{self, escape, Json};
use crate::parser::parse_snippet;
use crate::patch;
use crate::repair::{repair, Repaired};
use crate::runner;
pub use crate::session::{
    BuildError, BuildReport, OpenError, OutlineEntry, PatchReport, Session, TreeNode,
};
use crate::testing;

/// Most output of a program `run` keeps.
const RUN_OUTPUT_CAP: usize = 64 * 1024;
const RUN_TIMEOUT_MS: usize = 5_000;
const RUN_TIMEOUT_MAX_MS: usize = 60_000;

pub fn diagnostics_json(diags: &[Diagnostic]) -> String {
    let items: Vec<String> = diags.iter().map(Diagnostic::to_json).collect();
    format!(
        "\"errors\":{},\"diagnostics\":[{}]",
        diags.len(),
        items.join(",")
    )
}

/// What a reply says besides `us`.
fn error_reply(message: &str) -> String {
    format!("\"ok\":false,\"error\":{}", escape(message))
}

fn str_field<'a>(req: &'a Json, key: &str) -> Result<&'a str, String> {
    req.get(key)
        .and_then(Json::as_str)
        .ok_or_else(|| format!("the request needs a string `{key}`"))
}

fn parse_reply(text: &str) -> String {
    match parse_snippet(Category::Item, text) {
        Ok(_) => "\"ok\":true".to_string(),
        Err(e) => {
            let (start, end) = (
                line_col(text, e.start as usize),
                line_col(text, e.end as usize),
            );
            format!(
                "\"ok\":false,\"code\":{},\"message\":{},\"span\":{{\"start\":{{\"line\":{},\"col\":{}}},\"end\":{{\"line\":{},\"col\":{}}}}}",
                escape(e.code),
                escape(&e.msg),
                start.line,
                start.col,
                end.line,
                end.col
            )
        }
    }
}

fn outline_reply(s: &mut Session) -> String {
    let files: Vec<String> = s.file_paths().into_iter().map(escape).collect();
    let functions: Vec<String> = s
        .outline()
        .iter()
        .map(|f| {
            format!(
                "{{\"id\":{},\"name\":{},\"kind\":\"{}\",\"file\":{},\"line\":{},\"lines\":{},\"errors\":{},\"duplicate\":{}}}",
                f.id,
                escape(&f.name),
                f.kind,
                f.file,
                f.line,
                f.lines,
                f.errors,
                f.duplicate
            )
        })
        .collect();
    format!(
        "\"ok\":true,\"files\":[{}],\"functions\":[{}]",
        files.join(","),
        functions.join(",")
    )
}

/// Builds, runs what was built and reports how it went. Without `out` the
/// program goes to a scratch file that is removed afterwards.
fn run_reply(s: &mut Session, req: &Json) -> String {
    // Removed at the end of this function.
    let scratch = match req.get("out") {
        Some(_) => None,
        None => match testing::Scratch::new("run") {
            Ok(s) => Some(s),
            Err(e) => return error_reply(&e),
        },
    };
    let out = match (&scratch, str_field(req, "out")) {
        (Some(s), _) => s.exe.clone(),
        // Started by its bare name it would be looked for elsewhere.
        (None, Ok(p)) => std::path::absolute(p).unwrap_or_else(|_| PathBuf::from(p)),
        (None, Err(e)) => return error_reply(&e),
    };
    let input = runner::Input {
        args: req
            .get("args")
            .and_then(Json::as_arr)
            .unwrap_or_default()
            .iter()
            .filter_map(|a| a.as_str().map(str::to_string))
            .collect(),
        stdin: str_field(req, "stdin").unwrap_or_default().to_string(),
        folder: None,
    };
    let limit_ms = req
        .get("timeout_ms")
        .and_then(Json::as_usize)
        .unwrap_or(RUN_TIMEOUT_MS)
        .min(RUN_TIMEOUT_MAX_MS);
    let built = match s.build(&out) {
        Ok(b) => b,
        Err(BuildError::Diagnostics(d)) => {
            return format!("\"ok\":false,{}", diagnostics_json(&d));
        }
        Err(BuildError::Failed(e)) => return error_reply(&e),
    };
    let limit = Duration::from_millis(limit_ms as u64);
    let ran = runner::run(&out, &input, limit, RUN_OUTPUT_CAP);
    drop(scratch);
    match ran {
        Err(e) => error_reply(&format!("cannot run `{}`: {e}", out.display())),
        Ok(r) => format!(
            "\"ok\":true,\"exit\":{},\"timed_out\":{},\"stdout\":{},\"stderr\":{},\"truncated\":{},\"run_us\":{},\"bytes\":{},\"regenerated\":{}",
            r.exit.map_or("null".to_string(), |c| c.to_string()),
            r.timed_out,
            escape(&r.stdout),
            escape(&r.stderr),
            r.truncated,
            r.micros,
            built.bytes,
            built.regenerated
        ),
    }
}

/// Result of one request: the reply line, and whether the server should stop.
pub(crate) fn handle(session: &mut Option<Session>, line: &str) -> (String, bool) {
    let started = Instant::now();
    let (body, quit) = match json::parse(line) {
        Err(e) => (error_reply(&format!("bad request: {e}")), false),
        Ok(req) => match str_field(&req, "cmd") {
            Err(e) => (error_reply(&e), false),
            Ok("shutdown") => ("\"ok\":true".to_string(), true),
            Ok(cmd) => (answer(session, cmd, &req), false),
        },
    };
    let us = started.elapsed().as_micros();
    (format!("{{{body},\"us\":{us}}}"), quit)
}

fn answer(session: &mut Option<Session>, cmd: &str, req: &Json) -> String {
    if cmd == "parse" {
        return match str_field(req, "text") {
            Ok(text) => parse_reply(text),
            Err(e) => error_reply(&e),
        };
    }
    if cmd == "open" {
        return match str_field(req, "path").map(|p| Session::open(Path::new(p))) {
            Err(e) | Ok(Err(OpenError::Io(e))) => error_reply(&e),
            Ok(Err(OpenError::Syntax(diags))) => {
                format!("\"ok\":false,{}", diagnostics_json(&diags))
            }
            Ok(Ok(mut s)) => {
                let diags = s.diagnostics();
                let body = format!(
                    "\"ok\":true,\"functions\":{},{}",
                    s.functions(),
                    diagnostics_json(&diags)
                );
                *session = Some(s);
                body
            }
        };
    }
    match session.as_mut() {
        Some(s) => respond(s, cmd, req),
        None => error_reply("no project is open; send {\"cmd\":\"open\",\"path\":...} first"),
    }
}

/// The comment lines of a node as a member of its object, if there are any.
fn lines(key: &str, comments: &[String]) -> String {
    if comments.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = comments.iter().map(|c| escape(c)).collect();
    format!(",\"{key}\":[{}]", lines.join(","))
}

fn respond(s: &mut Session, cmd: &str, req: &Json) -> String {
    match cmd {
        "check" => {
            let diags = s.diagnostics();
            format!("\"ok\":{},{}", diags.is_empty(), diagnostics_json(&diags))
        }
        "patch" => {
            let Some(spec) = req.get("patch") else {
                return error_reply("the request needs a `patch`");
            };
            let ops = match patch::ops_from_json(spec) {
                Ok(o) => o,
                Err(e) => return error_reply(&e),
            };
            match s.patch(&ops) {
                Ok(r) => {
                    let diags = s.diagnostics();
                    format!(
                        "\"ok\":true,\"applied\":{},\"rechecked\":{},{}",
                        r.applied,
                        r.rechecked,
                        diagnostics_json(&diags)
                    )
                }
                Err(e) => error_reply(&e),
            }
        }
        "fix" => {
            let fixed: Vec<String> = repair(s).iter().map(Repaired::to_json).collect();
            format!(
                "\"ok\":true,\"fixed\":[{}],{}",
                fixed.join(","),
                diagnostics_json(&s.diagnostics())
            )
        }
        "tree" => match str_field(req, "fn") {
            Err(e) => error_reply(&e),
            Ok(name) => match s.tree(name) {
                None => error_reply(&format!("no function named `{name}`")),
                Some(nodes) => {
                    let items: Vec<String> = nodes
                        .iter()
                        .map(|n| {
                            format!(
                                "{{\"path\":{},\"kind\":{},\"value\":{},\"hash\":{}{}{}}}",
                                escape(&n.path),
                                escape(n.kind),
                                escape(&n.value),
                                escape(&n.hash),
                                lines("comments", &n.comments),
                                lines("end_comments", &n.end_comments)
                            )
                        })
                        .collect();
                    format!("\"ok\":true,\"nodes\":[{}]", items.join(","))
                }
            },
        },
        "print" => match str_field(req, "fn") {
            Err(e) => error_reply(&e),
            Ok(name) => match s.text(name) {
                None => error_reply(&format!("no function named `{name}`")),
                Some(text) => format!("\"ok\":true,\"text\":{}", escape(&text)),
            },
        },
        "build" => match str_field(req, "out") {
            Err(e) => error_reply(&e),
            Ok(out) => match s.build(Path::new(out)) {
                Ok(r) => format!(
                    "\"ok\":true,\"output\":{},\"bytes\":{},\"functions\":{},\"regenerated\":{}",
                    escape(out),
                    r.bytes,
                    s.functions(),
                    r.regenerated
                ),
                Err(BuildError::Diagnostics(d)) => {
                    format!("\"ok\":false,{}", diagnostics_json(&d))
                }
                Err(BuildError::Failed(e)) => error_reply(&e),
            },
        },
        "outline" => outline_reply(s),
        "run" => run_reply(s, req),
        "save" => match s.save() {
            Ok(files) => {
                let paths: Vec<String> = files.iter().map(|p| escape(p)).collect();
                format!(
                    "\"ok\":true,\"files\":{},\"written\":[{}]",
                    files.len(),
                    paths.join(",")
                )
            }
            Err(e) => error_reply(&e),
        },
        other => error_reply(&format!("unknown command `{other}`")),
    }
}

/// Serves requests until `shutdown` or the end of the input.
pub fn serve(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut session: Option<Session> = None;
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        if input.read_until(b'\n', &mut bytes)? == 0 {
            break;
        }
        // One bad line is no reason to lose the project that is open.
        let (reply, quit) = match std::str::from_utf8(&bytes) {
            Ok(line) if line.trim().is_empty() => continue,
            Ok(line) => handle(&mut session, line.trim_start_matches('\u{feff}')),
            Err(e) => (
                format!(
                    "{{{},\"us\":0}}",
                    error_reply(&format!("bad request: a line that is no UTF-8: {e}"))
                ),
                false,
            ),
        };
        writeln!(output, "{reply}")?;
        output.flush()?;
        if quit {
            break;
        }
    }
    // The process exits next; freeing the whole tree one node at a time would
    // only delay that.
    std::mem::forget(session);
    Ok(())
}
