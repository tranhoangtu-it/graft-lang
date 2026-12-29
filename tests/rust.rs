//! Programs that were written as Rust and that Graft reads as they are. The files `.out` hold
//! what they print when `rustc` compiles them.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Runs a command with some input, and returns what it printed.
fn run(command: &mut Command, input: &str) -> Result<String, String> {
    use std::io::Write;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        // A program need not read all of it.
        let _ = stdin.write_all(input.as_bytes());
    }
    let done = child.wait_with_output().map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&done.stdout).replace("\r\n", "\n");
    match done.status.success() {
        true => Ok(said),
        false => Err(format!("{said}{}", String::from_utf8_lossy(&done.stderr))),
    }
}

/// Compiles a Rust program with the fixes Graft is sure of, runs it, and says what differs.
fn differs(scratch: &Path, program: &Path, input: &str, want: &str) -> Option<String> {
    let stem = program.file_stem().unwrap_or_default().to_string_lossy();
    let of = program
        .parent()
        .and_then(Path::file_name)
        .unwrap_or_default();
    let folder = scratch.join(of);
    std::fs::create_dir_all(&folder).expect("a folder to work in");
    for how in [&[][..], &["--release"]] {
        let source = folder.join(format!("{stem}{}.gft", how.len()));
        std::fs::copy(program, &source).expect("the program is there");
        let exe = source.with_extension("exe");
        let mut build = Command::new(env!("CARGO_BIN_EXE_graft"));
        build
            .args(["build", "--fix"])
            .args(how)
            .arg(&source)
            .arg("-o")
            .arg(&exe);
        let got = run(&mut build, "").and_then(|_| run(&mut Command::new(&exe), input));
        match got {
            Err(why) => return Some(format!("{stem} {how:?}: {why}")),
            Ok(got) if got.trim_end() != want.trim_end() => {
                let mut lines = got.lines().zip(want.lines());
                let first = lines.find(|(g, w)| g != w);
                return Some(format!("{stem} {how:?} prints something else: {first:?}"));
            }
            Ok(_) => {}
        }
    }
    None
}

fn programs(folder: &str) -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder)
        .expect("the folder is there")
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .collect();
    all.sort();
    all
}

fn all_agree(name: &str, cases: Vec<(PathBuf, String, String)>) {
    let scratch = common::scratch_dir(name);
    const THREADS: usize = 6;
    let part = cases.len().div_ceil(THREADS).max(1);
    let check = |(program, input, want): &(PathBuf, String, String)| {
        differs(&scratch, program, input, want)
    };
    let check = &check;
    let wrong: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = cases
            .chunks(part)
            .map(|all| s.spawn(move || all.iter().filter_map(check).collect::<Vec<String>>()))
            .collect();
        let found = parts.into_iter().map(|p| p.join().expect("a thread ends"));
        found.flatten().collect()
    });
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn rust_programs_print_the_same() {
    let cases = programs("tests/rust").into_iter().map(|p| {
        let want = std::fs::read_to_string(p.with_extension("out")).expect("what it prints");
        (p, String::new(), want)
    });
    all_agree("rust", cases.collect());
}

/// The example of a problem in the texts that the agents were given: its input and its output.
fn example_in(problems: &str, name: &str) -> (String, String) {
    let of = problems
        .split("\n== ")
        .find(|p| p.starts_with(&format!("{name}:")));
    let of = of.expect("the problem is there");
    let part = |from: &str, to: &str| {
        let rest = of.split_once(from).expect("where it starts").1;
        rest.split_once(to).expect("where it ends").0.to_string()
    };
    (
        part("Example input:\n", "Example output:"),
        part("Example output:\n", "End of example."),
    )
}

/// The same for the everyday problems, whose texts have the examples in them.
#[test]
fn everyday_programs_in_rust_give_the_answers_of_the_examples() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("benchmarks/agents/everyday");
    let problems = std::fs::read_to_string(folder.join("problems.txt")).expect("the problems");
    let mut cases = Vec::new();
    for agent in 1..=3 {
        for program in programs(&format!("benchmarks/agents/everyday/programs/rust-{agent}")) {
            // These two work with the bits of a `u128`.
            if program.ends_with("rust-2/p7.rs") || program.ends_with("rust-3/p7.rs") {
                continue;
            }
            let name = program.file_stem().unwrap_or_default().to_string_lossy();
            let (input, want) = example_in(&problems, &name);
            cases.push((program, input, want));
        }
    }
    assert_eq!(cases.len(), 22);
    all_agree("rust-everyday", cases);
}

/// What agents wrote as solutions of the problems in `benchmarks/agents`.
#[test]
fn solutions_in_rust_give_the_answers_of_the_examples() {
    let examples = [
        ("20", "13 10 1"),
        ("8 1 3 1 2", "3"),
        ("2 10 1000\n1 1\n0 1", "55"),
        ("360\n7", "360 = 2^3 * 3^2 * 5\n7 = 7"),
        ("5", "3 9"),
        ("3\n0 0\n4 0\n0 3", "2.500000"),
        ("2 3\n...\n...", "3"),
        (
            "1/2 + 1/3\n(2 -\n1/(2-2)",
            "5/6\nsyntax error\ndivision by zero",
        ),
    ];
    let mut cases = Vec::new();
    for agent in 1..=3 {
        let all = programs(&format!("benchmarks/agents/programs/rust-{agent}"));
        for (program, (input, want)) in all.into_iter().zip(examples) {
            cases.push((program, format!("{input}\n"), want.to_string()));
        }
    }
    assert_eq!(cases.len(), 24);
    all_agree("rust-agents", cases);
}
