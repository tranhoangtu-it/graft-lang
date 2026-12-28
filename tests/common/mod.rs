//! Shared helpers: build a program from source text, optionally run the exe.
#![allow(dead_code)]

pub mod interp;
pub mod linux;
pub mod random_program;

use graft::check;
use graft::diag::Diagnostic;
use graft::link::{self, Os};
use graft::lower;
use graft::optimize;
use graft::parser;
use graft::project::{syntax_diag, Project, SourceFile};

/// Runs `f` on a stack as large as the CLI's, for tests that recurse deeply.
pub fn on_big_stack<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(f)
        .expect("spawn big-stack thread")
        .join()
        .expect("must not crash")
}

pub fn project_from(src: &str) -> Result<Project, Box<Diagnostic>> {
    let parsed =
        parser::parse_file(src, 0).map_err(|e| Box::new(syntax_diag("test.gft", src, &e)))?;
    Ok(Project {
        files: vec![SourceFile {
            path: "test.gft".into(),
            text: src.into(),
        }],
        items: parsed.items,
    })
}

/// Error codes from the syntax check, or the semantic check when the syntax is fine.
pub fn diag_codes(src: &str) -> Vec<String> {
    match project_from(src) {
        Err(d) => vec![d.code],
        Ok(p) => check::check_project(&p)
            .into_iter()
            .map(|d| d.code)
            .collect(),
    }
}

/// The system the tests build for and run on: this machine's, unless
/// `GRAFT_TEST_TARGET=linux` sends every `run` through a Linux executable (on
/// Windows, via WSL), so the same suites check both backends.
pub fn target() -> Os {
    match std::env::var("GRAFT_TEST_TARGET").ok().as_deref() {
        None | Some("") => Os::host(),
        Some(name) => {
            Os::parse(name).unwrap_or_else(|| panic!("unknown GRAFT_TEST_TARGET `{name}`"))
        }
    }
}

pub fn compile(src: &str) -> Result<Vec<u8>, Vec<Diagnostic>> {
    compile_for(target(), src)
}

pub fn compile_for(os: Os, src: &str) -> Result<Vec<u8>, Vec<Diagnostic>> {
    compile_tier(os, src, false)
}

/// Like `compile_for`, with the release tier's rewrites applied first.
pub fn compile_release_for(os: Os, src: &str) -> Result<Vec<u8>, Vec<Diagnostic>> {
    compile_tier(os, src, true)
}

fn compile_tier(os: Os, src: &str, release: bool) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let proj = project_from(src).map_err(|d| vec![*d])?;
    let mut diags = check::check_project(&proj);
    diags.extend(check::check_main(&proj));
    if !diags.is_empty() {
        return Err(diags);
    }
    let sigs = check::signatures(&proj.items);
    let items = if release {
        optimize::program(&proj.items)
    } else {
        proj.items.clone()
    };
    let mut codes = Vec::new();
    for f in &items {
        codes.extend(lower::compile_item(f, &sigs).expect("codegen"));
    }
    let program = link::Program::new(vec!["test.gft".to_string()], &codes);
    Ok(link::link(os, &program).expect("link"))
}

/// What a program printed, what it reported as errors, and its exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub out: String,
    pub err: String,
    pub code: i32,
}

impl Ran {
    /// Whether two runs agree in everything but the line that says where an
    /// error happened.
    pub fn same_but_place(&self, other: &Ran) -> bool {
        let reason = |r: &Ran| r.err.lines().next().map(str::to_string);
        self.out == other.out && self.code == other.code && reason(self) == reason(other)
    }
}

/// Builds and runs the program; returns (stdout, exit code).
pub fn run(src: &str) -> (String, i32) {
    let ran = run_tier(src, false);
    (ran.out, ran.code)
}

/// Like `run`, for a program built with the release tier's rewrites.
pub fn run_release(src: &str) -> (String, i32) {
    let ran = run_tier(src, true);
    (ran.out, ran.code)
}

/// Like `run`, with what the program wrote to its error stream.
pub fn run_full(src: &str) -> Ran {
    run_tier(src, false)
}

pub fn run_tier(src: &str, release: bool) -> Ran {
    let os = target();
    let image = match compile_tier(os, src, release) {
        Ok(b) => b,
        Err(d) => panic!(
            "program should compile, got: {:?}",
            d.iter().map(Diagnostic::to_human).collect::<Vec<_>>()
        ),
    };
    match os {
        Os::Linux => {
            assert!(
                linux::available(),
                "cannot run Linux programs here (no bash, or WSL on Windows)"
            );
            linux::run_all_full(&[image], None).remove(0)
        }
        Os::Windows => run_windows_image(image),
    }
}

#[cfg(not(windows))]
fn run_windows_image(_image: Vec<u8>) -> Ran {
    panic!("Windows executables can only run on Windows")
}

#[cfg(windows)]
fn run_windows_image(exe: Vec<u8>) -> Ran {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("graft-tests-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join(format!("t{}.exe", COUNTER.fetch_add(1, Ordering::SeqCst)));
    std::fs::write(&path, exe).expect("write exe");
    let outcome = run_with_deadline(&path);
    let _ = std::fs::remove_file(&path);
    match outcome {
        Some(ran) => ran,
        None => panic!("the compiled program did not finish within {DEADLINE:?}"),
    }
}

/// A compiled program that loops forever must fail its test, not hang the suite.
const DEADLINE: std::time::Duration = std::time::Duration::from_secs(30);

/// Runs `exe`; `None` when it is killed at the deadline.
#[cfg(windows)]
fn run_with_deadline(exe: &std::path::Path) -> Option<Ran> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let mut child = Command::new(exe)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run exe");
    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut stderr = child.stderr.take().expect("piped stderr");
    let errors = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        bytes
    });
    let output = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait().expect("poll exe") {
            Some(status) => break Some(status),
            None if started.elapsed() > DEADLINE => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            None => std::thread::sleep(std::time::Duration::from_millis(2)),
        }
    };
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
    let out = text(output.join().expect("stdout reader"));
    let err = text(errors.join().expect("stderr reader"));
    status.map(|s| Ran {
        out,
        err,
        code: s.code().unwrap_or(-1),
    })
}
