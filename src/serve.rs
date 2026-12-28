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
//! | `{"cmd":"fix"}`                           | applies every fix the diagnostics offer until none is left: `fixed`, `errors`, `diagnostics` |
//! | `{"cmd":"tree","fn":"name"}`              | `nodes`: path, kind, value, hash              |
//! | `{"cmd":"print","fn":"name"}`             | `text`: canonical source of the function      |
//! | `{"cmd":"outline"}`                       | `files`, `functions`: id, name, kind (`fn`, `struct`, `enum`, `const`), file, line, lines, errors, duplicate |
//! | `{"cmd":"parse","text":"fn f() {}"}`      | `ok`, or `code`, `message`, `span` of the syntax error |
//! | `{"cmd":"build","out":"prog.exe"}`        | `bytes`, `regenerated`, or the diagnostics    |
//! | `{"cmd":"run","timeout_ms":5000}`         | builds, runs: `exit`, `stdout`, `timed_out`, or the diagnostics; `args` (a list) and `stdin` (a string) are optional |
//! | `{"cmd":"save"}`                          | writes every file back in canonical form      |
//! | `{"cmd":"shutdown"}`                      |                                               |
//!
//! A patch is all or nothing. Positions in diagnostics refer to the canonical
//! form of each file, which is what `save` writes. A function is named by its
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

fn error_reply(message: &str) -> String {
    format!("{{\"ok\":false,\"error\":{}}}", escape(message))
}

fn str_field<'a>(req: &'a Json, key: &str) -> Result<&'a str, String> {
    req.get(key)
        .and_then(Json::as_str)
        .ok_or_else(|| format!("the request needs a string `{key}`"))
}

fn parse_reply(text: &str, stamp: &dyn Fn(String) -> String) -> String {
    match parse_snippet(Category::Item, text) {
        Ok(_) => stamp("\"ok\":true".to_string()),
        Err(e) => {
            let (start, end) = (
                line_col(text, e.start as usize),
                line_col(text, e.end as usize),
            );
            stamp(format!(
                "\"ok\":false,\"code\":{},\"message\":{},\"span\":{{\"start\":{{\"line\":{},\"col\":{}}},\"end\":{{\"line\":{},\"col\":{}}}}}",
                escape(e.code),
                escape(&e.msg),
                start.line,
                start.col,
                end.line,
                end.col
            ))
        }
    }
}

fn outline_reply(s: &mut Session, stamp: &dyn Fn(String) -> String) -> String {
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
    stamp(format!(
        "\"ok\":true,\"files\":[{}],\"functions\":[{}]",
        files.join(","),
        functions.join(",")
    ))
}

/// Builds, runs what was built and reports how it went. Without `out` the
/// program goes to a scratch file that is removed afterwards.
fn run_reply(s: &mut Session, req: &Json, stamp: &dyn Fn(String) -> String) -> String {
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
        (None, Ok(p)) => PathBuf::from(p),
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
            return stamp(format!("\"ok\":false,{}", diagnostics_json(&d)));
        }
        Err(BuildError::Failed(e)) => return error_reply(&e),
    };
    let limit = Duration::from_millis(limit_ms as u64);
    let ran = runner::run(&out, &input, limit, RUN_OUTPUT_CAP);
    drop(scratch);
    match ran {
        Err(e) => error_reply(&format!("cannot run `{}`: {e}", out.display())),
        Ok(r) => stamp(format!(
            "\"ok\":true,\"exit\":{},\"timed_out\":{},\"stdout\":{},\"stderr\":{},\"truncated\":{},\"run_us\":{},\"bytes\":{},\"regenerated\":{}",
            r.exit.map_or("null".to_string(), |c| c.to_string()),
            r.timed_out,
            escape(&r.stdout),
            escape(&r.stderr),
            r.truncated,
            r.micros,
            built.bytes,
            built.regenerated
        )),
    }
}

/// Result of one request: the reply line, and whether the server should stop.
pub(crate) fn handle(session: &mut Option<Session>, line: &str) -> (String, bool) {
    let started = Instant::now();
    let req = match json::parse(line) {
        Ok(r) => r,
        Err(e) => return (error_reply(&format!("bad request: {e}")), false),
    };
    let cmd = match str_field(&req, "cmd") {
        Ok(c) => c,
        Err(e) => return (error_reply(&e), false),
    };
    let stamp = |body: String| format!("{{{body},\"us\":{}}}", started.elapsed().as_micros());
    if cmd == "shutdown" {
        return (stamp("\"ok\":true".to_string()), true);
    }
    if cmd == "parse" {
        let reply = match str_field(&req, "text") {
            Ok(text) => parse_reply(text, &stamp),
            Err(e) => error_reply(&e),
        };
        return (reply, false);
    }
    if cmd == "open" {
        let reply = match str_field(&req, "path").map(|p| Session::open(Path::new(p))) {
            Err(e) | Ok(Err(OpenError::Io(e))) => error_reply(&e),
            Ok(Err(OpenError::Syntax(diags))) => {
                stamp(format!("\"ok\":false,{}", diagnostics_json(&diags)))
            }
            Ok(Ok(mut s)) => {
                let diags = s.diagnostics();
                let body = format!(
                    "\"ok\":true,\"functions\":{},{}",
                    s.functions(),
                    diagnostics_json(&diags)
                );
                *session = Some(s);
                stamp(body)
            }
        };
        return (reply, false);
    }
    let Some(s) = session.as_mut() else {
        return (
            error_reply("no project is open; send {\"cmd\":\"open\",\"path\":...} first"),
            false,
        );
    };
    (respond(s, cmd, &req, &stamp), false)
}

fn respond(s: &mut Session, cmd: &str, req: &Json, stamp: &dyn Fn(String) -> String) -> String {
    match cmd {
        "check" => {
            let diags = s.diagnostics();
            stamp(format!(
                "\"ok\":{},{}",
                diags.is_empty(),
                diagnostics_json(&diags)
            ))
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
                    stamp(format!(
                        "\"ok\":true,\"applied\":{},\"rechecked\":{},{}",
                        r.applied,
                        r.rechecked,
                        diagnostics_json(&diags)
                    ))
                }
                Err(e) => error_reply(&e),
            }
        }
        "fix" => {
            let fixed: Vec<String> = repair(s).iter().map(Repaired::to_json).collect();
            stamp(format!(
                "\"ok\":true,\"fixed\":[{}],{}",
                fixed.join(","),
                diagnostics_json(&s.diagnostics())
            ))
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
                                "{{\"path\":{},\"kind\":{},\"value\":{},\"hash\":{}}}",
                                escape(&n.path),
                                escape(n.kind),
                                escape(&n.value),
                                escape(&n.hash)
                            )
                        })
                        .collect();
                    stamp(format!("\"ok\":true,\"nodes\":[{}]", items.join(",")))
                }
            },
        },
        "print" => match str_field(req, "fn") {
            Err(e) => error_reply(&e),
            Ok(name) => match s.text(name) {
                None => error_reply(&format!("no function named `{name}`")),
                Some(text) => stamp(format!("\"ok\":true,\"text\":{}", escape(&text))),
            },
        },
        "build" => match str_field(req, "out") {
            Err(e) => error_reply(&e),
            Ok(out) => match s.build(Path::new(out)) {
                Ok(r) => stamp(format!(
                    "\"ok\":true,\"output\":{},\"bytes\":{},\"functions\":{},\"regenerated\":{}",
                    escape(out),
                    r.bytes,
                    s.functions(),
                    r.regenerated
                )),
                Err(BuildError::Diagnostics(d)) => {
                    stamp(format!("\"ok\":false,{}", diagnostics_json(&d)))
                }
                Err(BuildError::Failed(e)) => error_reply(&e),
            },
        },
        "outline" => outline_reply(s, stamp),
        "run" => run_reply(s, req, stamp),
        "save" => match s.save() {
            Ok(n) => stamp(format!("\"ok\":true,\"files\":{n}")),
            Err(e) => error_reply(&e),
        },
        other => error_reply(&format!("unknown command `{other}`")),
    }
}

/// Serves requests until `shutdown` or the end of the input.
pub fn serve(input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut session: Option<Session> = None;
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let (reply, quit) = handle(&mut session, &line);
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
