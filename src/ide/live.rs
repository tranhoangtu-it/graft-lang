//! The program that runs while its project is edited in the browser. Every edit without errors
//! goes to it at once (`hot.rs`).

use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Instant;

use crate::hot::{Image, Takes};
use crate::json::{escape, Json};
use crate::serve::diagnostics_json;
use crate::session::Session;

/// How much of what a program says is kept for the page.
const KEPT: usize = 1 << 20;

/// What the program has said, but for `gone` bytes at the start.
#[derive(Default)]
struct Said {
    text: Vec<u8>,
    gone: usize,
}

impl Said {
    fn add(&mut self, more: &[u8]) {
        self.text.extend_from_slice(more);
        // Not for every little piece: moving the rest takes time.
        if self.text.len() > 2 * KEPT {
            let cut = self.text.len() - KEPT;
            self.text.drain(..cut);
            self.gone += cut;
        }
    }

    /// What follows the first `from` bytes, and how many bytes there are with that. A
    /// character that is not complete yet comes the next time.
    fn since(&self, from: usize) -> (String, usize) {
        let start = from.saturating_sub(self.gone).min(self.text.len());
        let mut rest = &self.text[start..];
        if let Err(e) = std::str::from_utf8(rest) {
            if e.error_len().is_none() {
                rest = &rest[..e.valid_up_to()];
            }
        }
        let text = String::from_utf8_lossy(rest).into_owned();
        (text, self.gone + start + rest.len())
    }
}

pub(super) struct Live {
    image: Image,
    child: Child,
    input: Option<ChildStdin>,
    said: Arc<Mutex<Said>>,
}

impl Drop for Live {
    fn drop(&mut self) {
        // It may be over already.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn follow(mut stream: impl Read + Send + 'static, said: &Arc<Mutex<Said>>) {
    let said = Arc::clone(said);
    thread::spawn(move || {
        let mut piece = [0; 8192];
        while let Ok(n) = stream.read(&mut piece) {
            if n == 0 {
                break;
            }
            let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
            said.add(&piece[..n]);
        }
    });
}

impl Live {
    fn start(session: &mut Session) -> Result<Live, String> {
        let (project, sigs) = session.runnable().map_err(|d| refused(&d))?;
        let image = Image::new(project, sigs).map_err(|e| failure(&e))?;
        let streams = [Stdio::piped(), Stdio::piped(), Stdio::piped()];
        let mut child = image.start(&[], streams).map_err(|e| failure(&e))?;
        let said = Arc::default();
        if let Some(out) = child.stdout.take() {
            follow(out, &said);
        }
        if let Some(errors) = child.stderr.take() {
            follow(errors, &said);
        }
        Ok(Live {
            image,
            input: child.stdin.take(),
            child,
            said,
        })
    }

    fn read(&mut self, from: usize) -> String {
        // First this: what it says before its end is then in the text of the next answer.
        let ended = self.child.try_wait().ok().flatten();
        let said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        let (text, next) = said.since(from);
        let state = match ended {
            Some(status) => format!("false,\"exit\":{}", status.code().unwrap_or(-1)),
            None => "true".to_string(),
        };
        format!(
            "{{\"ok\":true,\"text\":{},\"next\":{next},\"running\":{state}}}",
            escape(&text)
        )
    }

    fn apply(&mut self, session: &mut Session) -> Result<String, String> {
        let start = Instant::now();
        let (project, sigs) = session.runnable().map_err(|d| refused(&d))?;
        let applied = self.image.replace(project, sigs, Takes::Changes);
        let applied = applied.map_err(|e| failure(&e))?;
        let told = applied.told(start.elapsed());
        Ok(format!("{{\"ok\":true,\"told\":{}}}", escape(&told)))
    }
}

fn failure(why: &str) -> String {
    format!("{{\"ok\":false,\"error\":{}}}", escape(why))
}

fn refused(diags: &[crate::diag::Diagnostic]) -> String {
    let all = diagnostics_json(diags);
    format!("{{\"ok\":false,\"error\":\"the project has errors\",{all}}}")
}

/// Answers `{"cmd":"live","do":..}`: `start`, `read` what it said after the first `from`
/// bytes, `input` a `text`, `apply` the edits since, `stop`.
pub(super) fn answer(
    live: &Mutex<Option<Live>>,
    session: &Mutex<Option<Session>>,
    req: &Json,
) -> String {
    let session = || session.lock().unwrap_or_else(PoisonError::into_inner);
    let mut live = live.lock().unwrap_or_else(PoisonError::into_inner);
    let what = req.get("do").and_then(Json::as_str).unwrap_or_default();
    if what == "start" {
        *live = None;
        let started = match session().as_mut() {
            Some(session) => Live::start(session),
            None => Err(failure("no project is open")),
        };
        return match started {
            Ok(program) => {
                *live = Some(program);
                "{\"ok\":true}".to_string()
            }
            Err(reply) => reply,
        };
    }
    let Some(program) = live.as_mut() else {
        return failure("no program is running");
    };
    match what {
        "read" => program.read(req.get("from").and_then(Json::as_usize).unwrap_or(0)),
        "input" => {
            let text = req.get("text").and_then(Json::as_str).unwrap_or_default();
            let input = program.input.as_mut();
            let done = input.map(|i| i.write_all(text.as_bytes()).and_then(|()| i.flush()));
            match done {
                Some(Ok(())) => "{\"ok\":true}".to_string(),
                _ => failure("the program does not read any more"),
            }
        }
        "apply" => match session().as_mut() {
            Some(session) => program.apply(session).unwrap_or_else(|reply| reply),
            None => failure("no project is open"),
        },
        "stop" => {
            *live = None;
            "{\"ok\":true}".to_string()
        }
        _ => failure("`do` is one of start, read, input, apply, stop"),
    }
}
