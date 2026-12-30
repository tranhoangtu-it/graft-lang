//! What `rustc` makes of Rust programs, to check the reference interpreter itself.
#![allow(dead_code)]

use std::process::Command;

use graft::runner::Input;

/// What a program printed, and whether a panic ended it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed {
    pub out: String,
    pub panicked: bool,
}

const MARK: &str = "=== the program ";

/// Runs whole Rust programs, all of them compiled as one, which takes a fraction of the time.
/// Whole numbers wrap around as they do in Graft.
pub fn run_all(tag: &str, programs: &[String]) -> Vec<Printed> {
    let dir = super::scratch_dir(tag);
    let (source, exe) = (dir.join("all.rs"), dir.join("all.exe"));
    std::fs::write(&source, together(programs)).expect("write the programs");
    let made = Command::new(std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string()))
        .args(["--edition", "2021", "--cap-lints", "allow"])
        .args(["-C", "overflow-checks=off", "-C", "debuginfo=0"])
        .args(["--error-format", "short", "-o"])
        .args([&exe, &source])
        .output()
        .expect("`rustc` runs, which this test compares with");
    assert!(
        made.status.success(),
        "rustc refuses a program in {}:\n{}",
        source.display(),
        String::from_utf8_lossy(&made.stderr)
    );
    let said = super::run_exe(&exe, &Input::default()).out;
    let _ = std::fs::remove_dir_all(&dir);
    let parts: Vec<&str> = said.split(MARK).skip(1).collect();
    assert_eq!(parts.len(), programs.len(), "every program ends");
    let printed = |part: &&str| {
        let (first, out) = part.split_once('\n').expect("how it ended");
        Printed {
            out: out.to_string(),
            panicked: first == "panicked",
        }
    };
    parts.iter().map(printed).collect()
}

/// One program with a module for each. How a program ended is known only behind it, so what it
/// prints is held back: `println!` in a module writes to a text first.
fn together(programs: &[String]) -> String {
    let mut all = String::from(
        "use std::cell::RefCell;
thread_local! { static OUT: RefCell<String> = RefCell::new(String::new()); }
macro_rules! println {
    ($($what:tt)*) => {{
        let line = format!($($what)*);
        OUT.with(|out| { let mut out = out.borrow_mut(); out.push_str(&line); out.push('\\n'); });
    }};
}
",
    );
    let mut calls = String::new();
    for (i, text) in programs.iter().enumerate() {
        let text = text.replace("fn main()", "pub fn main()");
        all += &format!("mod p{i} {{\nuse super::OUT;\n{text}}}\n");
        calls += &format!("    run(p{i}::main);\n");
    }
    all += &format!(
        "fn run(program: fn()) {{
    let how = match std::panic::catch_unwind(program) {{ Ok(()) => \"ended\", Err(_) => \"panicked\" }};
    let out = OUT.with(|out| out.take());
    print!(\"{MARK}{{how}}\\n{{out}}\");
}}
fn main() {{
    std::panic::set_hook(Box::new(|_| {{}}));
{calls}}}
"
    );
    all
}
