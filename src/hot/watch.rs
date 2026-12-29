//! `graft run --hot`: looks at the files of a project while its program runs, and hands every
//! change to the program.

use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, Instant, SystemTime};

use super::{Applied, Image, Takes, MAIN};
use crate::check;
use crate::diag::Diagnostic;
use crate::json::escape;
use crate::project::{self, Project};

/// What a program ends with that could not bring the area into its memory.
const NO_AREA: i32 = 178;

/// How often the files are looked at.
const LOOK_EVERY: Duration = Duration::from_millis(40);
/// An editor can write a file in several steps. It is read when nothing has changed for
/// this long.
const SETTLED_AFTER: Duration = Duration::from_millis(15);

/// The files of the project, with what tells when one changes.
type Stamps = Vec<(PathBuf, Option<SystemTime>, u64)>;

fn stamps(path: &Path) -> Stamps {
    let files = project::source_paths(path).unwrap_or_default();
    let stamp = |p: PathBuf| {
        let about = std::fs::metadata(&p).ok();
        let time = about.as_ref().and_then(|a| a.modified().ok());
        (p, time, about.map_or(0, |a| a.len()))
    };
    files.into_iter().map(stamp).collect()
}

/// What happened to a running program, for a person or for a tool.
struct Teller {
    as_json: bool,
}

impl Teller {
    fn says(&self, event: &str, fields: &str, text: &str) {
        match self.as_json {
            true => eprintln!("{{\"hot\":{}{fields}}}", escape(event)),
            false => eprintln!("[hot] {text}"),
        }
    }

    fn applied(&self, a: &Applied, took: Duration) {
        let list = |names: &[String]| {
            let names: Vec<String> = names.iter().map(|n| escape(n)).collect();
            format!("[{}]", names.join(","))
        };
        let ms = took.as_secs_f64() * 1000.0;
        let fields = format!(
            ",\"live\":{},\"waiting\":{},\"unused\":{},\"kept\":{},\"ms\":{ms:.1}",
            list(&a.live),
            list(&a.waiting),
            list(&a.unused),
            list(&a.kept)
        );
        let mut said = Vec::new();
        if !a.live.is_empty() {
            said.push(format!("{} from now on ({ms:.0} ms)", a.live.join(", ")));
        }
        if a.waiting.iter().any(|n| n == MAIN) {
            said.push(
                "what changed in `main` waits for the next start, for the variables around \
                 its loop are others now, or it has none"
                    .into(),
            );
        }
        let others: Vec<&str> = a
            .waiting
            .iter()
            .map(String::as_str)
            .filter(|n| *n != MAIN)
            .collect();
        if !others.is_empty() {
            said.push(format!("the next start brings {}", others.join(", ")));
        }
        if !a.kept.is_empty() {
            said.push(format!(
                "a loop that is running in {} goes on as it was, for the variables around it are \
                 others now",
                a.kept.join(", ")
            ));
        }
        if !a.unused.is_empty() {
            said.push(format!("nothing calls {}", a.unused.join(", ")));
        }
        if said.is_empty() {
            said.push("nothing to change".into());
        }
        self.says("applied", &fields, &said.join("; "));
    }

    fn refused(&self, diags: &[Diagnostic]) {
        if self.as_json {
            let all: Vec<String> = diags.iter().map(Diagnostic::to_json).collect();
            self.says(
                "errors",
                &format!(",\"diagnostics\":[{}]", all.join(",")),
                "",
            );
            return;
        }
        for d in diags {
            eprintln!("{}", d.to_human());
        }
        self.says("errors", "", "the program goes on as it was");
    }

    fn failed(&self, why: &str) {
        self.says("failed", &format!(",\"error\":{}", escape(why)), why);
    }
}

/// A program that ends with the one who watches it. It may be over already.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Runs a project and hands every change of its files to the running program, until that
/// ends. Gives its exit code. `load` reads and checks the project.
pub fn run(
    path: &Path,
    args: &[String],
    as_json: bool,
    load: impl Fn() -> Result<(Project, Vec<Diagnostic>), String>,
) -> Result<i32, String> {
    let teller = Teller { as_json };
    let mut seen = stamps(path);
    let (project, diags) = load()?;
    if !diags.is_empty() {
        teller.refused(&diags);
        return Ok(1);
    }
    let sigs = check::signatures(&project.items);
    let mut image = Image::new(&project, &sigs)?;
    let streams = [Stdio::inherit(), Stdio::inherit(), Stdio::inherit()];
    let mut running = Running(image.start(args, streams)?);
    drop(project);
    loop {
        if let Some(status) = running.0.try_wait().map_err(|e| e.to_string())? {
            let code = status.code().unwrap_or(2);
            if code == NO_AREA {
                return Err(
                    "the system does not let the program share memory with this one".into(),
                );
            }
            return Ok(code);
        }
        std::thread::sleep(LOOK_EVERY);
        let mut now = stamps(path);
        if now == seen || now.is_empty() {
            continue;
        }
        loop {
            std::thread::sleep(SETTLED_AFTER);
            let later = stamps(path);
            if later == now {
                break;
            }
            now = later;
        }
        seen = now;
        let start = Instant::now();
        match load() {
            Err(why) => teller.failed(&why),
            Ok((_, diags)) if !diags.is_empty() => teller.refused(&diags),
            Ok((project, _)) => {
                let sigs = check::signatures(&project.items);
                match image.replace(&project, &sigs, Takes::Changes) {
                    Ok(applied) => teller.applied(&applied, start.elapsed()),
                    Err(why) => teller.failed(&why),
                }
            }
        }
    }
}
