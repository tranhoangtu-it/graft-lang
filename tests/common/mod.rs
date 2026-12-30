//! Shared helpers: build a program from source text, optionally run the exe.
#![allow(dead_code)]

pub mod chain_table;
pub mod interp;
pub mod linux;
pub mod random_chain;
pub mod random_program;
pub mod rustc;
pub mod shrink;

use graft::build;
use graft::check;
use graft::diag::Diagnostic;
use graft::link::Os;
use graft::optimize;
use graft::parser;
use graft::project::{syntax_diag, Project, SourceFile};
use graft::runner::{self, Input};
use graft::session::Session;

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
        files: vec![SourceFile::new("test.gft", src)],
        items: parsed.items,
    })
}

/// A checked program whose text is Rust, with everything put right that a build reads as it is
/// meant, and the errors that are left. `Err` when it can't even be read.
pub fn project_from_rust(src: &str) -> Result<(Project, Vec<Diagnostic>), Vec<Diagnostic>> {
    let mut session = Session::from_sources(&[("main.gft", src)])?;
    graft::repair::understand(&mut session);
    let left = session.diagnostics();
    Ok((session.into_project(), left))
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
    Ok(link(os, &proj, release))
}

fn link(os: Os, proj: &Project, release: bool) -> Vec<u8> {
    let sigs = check::signatures(&proj.items);
    let code = if release {
        let items = optimize::program(&proj.items, "main");
        build::compile_release(os, &items, &sigs, "main").expect("codegen")
    } else {
        build::compile(os, &proj.items, &sigs, "main").expect("codegen")
    };
    code.link(vec!["test.gft".to_string()]).expect("link")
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

/// A number from the environment, such as how many cases a random test tries.
pub fn setting(name: &str, otherwise: u64) -> u64 {
    let given = std::env::var(name).ok();
    given.and_then(|v| v.parse().ok()).unwrap_or(otherwise)
}

/// The number the random tests start to count from. Each number gives one case, always the same.
pub fn first_seed() -> u64 {
    setting("GRAFT_FIRST_SEED", 0)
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
    with_exe(exe, |path| run_exe(path, &Input::default()))
}

/// Puts an executable into a file for as long as `run` takes.
#[cfg(windows)]
fn with_exe<T>(exe: Vec<u8>, run: impl FnOnce(&std::path::Path) -> T) -> T {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("graft-tests-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join(format!("t{}.exe", COUNTER.fetch_add(1, Ordering::SeqCst)));
    std::fs::write(&path, exe).expect("write exe");
    let ran = run(&path);
    let _ = std::fs::remove_file(&path);
    ran
}

/// Builds a program that has been checked and runs it. `None` when it is not done in time.
#[cfg(windows)]
pub fn run_project(proj: &Project, release: bool, deadline: std::time::Duration) -> Option<Ran> {
    let image = link(Os::Windows, proj, release);
    let r = with_exe(image, |exe| {
        runner::run(exe, &Input::default(), deadline, OUTPUT_CAP).expect("run exe")
    });
    (!r.timed_out).then(|| Ran {
        out: r.stdout,
        err: r.stderr,
        code: r.exit.unwrap_or(-1),
    })
}

/// A new folder for the files of one test.
pub fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("graft-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// A compiled program that loops forever must fail its test, not hang the suite.
const DEADLINE: std::time::Duration = std::time::Duration::from_secs(30);

/// Most output of one program that is kept.
const OUTPUT_CAP: usize = 64 << 20;

pub fn run_exe(exe: &std::path::Path, input: &Input) -> Ran {
    let r = runner::run(exe, input, DEADLINE, OUTPUT_CAP).expect("run exe");
    assert!(
        !r.timed_out,
        "the compiled program did not finish within {DEADLINE:?}"
    );
    Ran {
        out: r.stdout,
        err: r.stderr,
        code: r.exit.unwrap_or(-1),
    }
}

/// Runs a program built both ways, on this system and on Linux.
pub fn run_everywhere(tag: &str, src: &str, stdin: &str) -> Vec<Ran> {
    let mut ran = Vec::new();
    for release in [false, true] {
        let image = |os| {
            let built = if release {
                compile_release_for(os, src)
            } else {
                compile_for(os, src)
            };
            built.unwrap_or_else(|d| panic!("{}", d[0].to_human()))
        };
        if cfg!(windows) {
            let dir = scratch_dir(tag);
            let exe = dir.join("program.exe");
            std::fs::write(&exe, image(Os::Windows)).expect("write the program");
            let input = Input {
                stdin: stdin.to_string(),
                ..Input::default()
            };
            ran.push(run_exe(&exe, &input));
            let _ = std::fs::remove_dir_all(&dir);
        }
        if linux::available() {
            let job = linux::Job {
                image: image(Os::Linux),
                stdin: stdin.to_string(),
            };
            ran.extend(linux::run_jobs(&[job], None));
        }
    }
    ran
}
