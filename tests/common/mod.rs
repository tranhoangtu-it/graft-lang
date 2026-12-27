//! Shared helpers: build a program from source text, optionally run the exe.
#![allow(dead_code)]

pub mod interp;
pub mod random_program;

use graft::check;
use graft::codegen;
use graft::diag::Diagnostic;
use graft::link;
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

pub fn compile(src: &str) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let proj = project_from(src).map_err(|d| vec![*d])?;
    let mut diags = check::check_project(&proj);
    diags.extend(check::check_main(&proj));
    if !diags.is_empty() {
        return Err(diags);
    }
    let mut codes = Vec::new();
    for f in &proj.items {
        codes.push(codegen::gen_fn(f).expect("codegen"));
    }
    Ok(link::link(&codes).expect("link"))
}

/// Builds and runs the program; returns (stdout with `\n` newlines, exit code).
#[cfg(windows)]
pub fn run(src: &str) -> (String, i32) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let exe = match compile(src) {
        Ok(b) => b,
        Err(d) => panic!(
            "program should compile, got: {:?}",
            d.iter().map(Diagnostic::to_human).collect::<Vec<_>>()
        ),
    };
    let dir = std::env::temp_dir().join(format!("graft-tests-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join(format!("t{}.exe", COUNTER.fetch_add(1, Ordering::SeqCst)));
    std::fs::write(&path, exe).expect("write exe");
    let out = std::process::Command::new(&path).output().expect("run exe");
    let _ = std::fs::remove_file(&path);
    (
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"),
        out.status.code().unwrap_or(-1),
    )
}
