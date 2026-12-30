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
/// Whole numbers wrap around as they do in Graft. `Err` says why `rustc` refuses a program; the
/// others run without it.
pub fn run_all(tag: &str, programs: &[String]) -> Vec<Result<Printed, String>> {
    let dir = super::scratch_dir(tag);
    let (source, exe) = (dir.join("all.rs"), dir.join("all.exe"));
    let mut all: Vec<Result<Printed, String>> = vec![Err(String::new()); programs.len()];
    let mut left: Vec<usize> = (0..programs.len()).collect();
    // Some errors are looked for only where there are no others, so this can take a few rounds.
    loop {
        let (text, starts) = together(&left, programs);
        std::fs::write(&source, text).expect("write the programs");
        let made = Command::new(std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string()))
            .args(["--edition", "2021", "--cap-lints", "allow"])
            .args(["-C", "overflow-checks=off", "-C", "debuginfo=0"])
            .args(["--error-format", "short", "-o"])
            .args([&exe, &source])
            .output()
            .expect("`rustc` runs, which this test compares with");
        if made.status.success() {
            break;
        }
        let said = String::from_utf8_lossy(&made.stderr);
        let before = left.len();
        for (line, why) in said.lines().filter_map(error_at) {
            // The last program that begins above the line.
            let after = starts.partition_point(|start| *start <= line);
            if let Some(at) = after.checked_sub(1) {
                all[left[at]] = Err(why.to_string());
            }
        }
        left.retain(|i| all[*i].as_ref().is_err_and(String::is_empty));
        assert!(left.len() < before, "rustc refuses all of it:\n{said}");
    }
    let said = super::run_exe(&exe, &Input::default()).out;
    let _ = std::fs::remove_dir_all(&dir);
    let parts: Vec<&str> = said.split(MARK).skip(1).collect();
    assert_eq!(parts.len(), left.len(), "every program ends");
    for (i, part) in left.into_iter().zip(parts) {
        let (first, out) = part.split_once('\n').expect("how it ended");
        all[i] = Ok(Printed {
            out: out.to_string(),
            panicked: first == "panicked",
        });
    }
    all
}

/// The line of an error and what is wrong there: `C:\all.rs:31447:35: error[E0277]: ..`.
fn error_at(said: &str) -> Option<(usize, &str)> {
    let (place, _) = said.split_once(": error")?;
    let mut numbers = place.rsplit(':');
    let line = numbers.nth(1)?.parse().ok()?;
    Some((line, &said[place.len() + 2..]))
}

/// One program with a module for each of the chosen ones, and the lines where these begin. How a
/// program ended is known only behind it, so what it prints is held back: `println!` in a module
/// writes to a text first.
fn together(chosen: &[usize], programs: &[String]) -> (String, Vec<usize>) {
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
    let mut starts = Vec::new();
    let mut line = all.lines().count() + 1;
    for i in chosen {
        let text = programs[*i].replace("fn main()", "pub fn main()");
        let module = format!("mod p{i} {{\nuse super::OUT;\n{text}}}\n");
        starts.push(line);
        line += module.lines().count();
        all += &module;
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
    (all, starts)
}
