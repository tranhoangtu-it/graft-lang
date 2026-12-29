//! Differential test: random programs are compiled to real executables and run, and
//! what they print, report and end with must equal what the reference interpreter
//! says.
#![cfg(windows)]

mod common;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};

use common::{
    first_seed, interp, on_big_stack, project_from, random_program, run_tier, setting, Ran,
};

/// What the programs must keep on doing, by a piece of source that shows it, and how
/// many in a hundred at least. That is far below what is usual, since other programs are
/// tried each time.
const FEATURES: [(&str, usize); 45] = [
    ("(match ", 40),
    ("match ", 70),
    ("if let ", 3),
    ("for ", 70),
    ("while (", 35),
    ("loop {", 20),
    ("?;", 5),
    ("clone(", 50),
    ("format(", 50),
    ("sort_by(", 1),
    ("map<", 30),
    ("option<", 35),
    ("result<", 15),
    ("::More", 15),
    ("&mut m", 40),
    ("remove(", 2),
    ("continue;", 8),
    ("break;", 25),
    ("+= ", 60),
    ("fn r", 25),
    ("return h", 1),
    ("= &mut ", 7),
    ("= &v", 3),
    ("..=", 10),
    ("while let ", 1),
    (")? ", 1),
    ("either(", 40),
    ("doubled(", 3),
    ("K1", 15),
    (": [i64;", 10),
    (".map(|", 10),
    (".filter(|", 1),
    (".fold(", 3),
    (".sort_by_key(|", 2),
    ("] += ", 3),
    ("let (", 40),
    ("set<", 15),
    ("big(", 15),
    (".rev()", 15),
    ("some((", 1),
    // Patterns with a condition, labels, and lambdas that change what is around them.
    (" if (", 3),
    ("break 'l", 1),
    ("{ a0:", 5),
    (": i64| { v", 1),
    (".for_each(f", 1),
];

/// Most failures that are written out.
const MOST_SHOWN: usize = 12;

/// How many programs have each of the features.
struct Counts([usize; FEATURES.len()]);

impl Default for Counts {
    fn default() -> Counts {
        Counts([0; FEATURES.len()])
    }
}

#[derive(Default)]
struct Stats {
    compared: usize,
    skipped_slow: usize,
    trapped: usize,
    printed_lines: usize,
    inlined: usize,
    features: Counts,
}

/// Calls of the generator's functions of one expression (`h0`, ..) in a tree.
fn pure_calls(n: &graft::ast::Node) -> usize {
    let is_pure = n.kind == graft::ast::Kind::Call
        && n.val.starts_with('h')
        && n.val.ends_with(|c: char| c.is_ascii_digit());
    usize::from(is_pure) + n.kids.iter().map(pure_calls).sum::<usize>()
}

/// The line a diagnostic is about, as part of what a failure says.
fn refused(what: &str, d: &graft::diag::Diagnostic, src: &str) -> String {
    let line = src.lines().nth(d.start.line.saturating_sub(1));
    format!(
        "the generator made code {what}: {}: {}\n    {}",
        d.code,
        d.message,
        line.unwrap_or("")
    )
}

/// The first line in which two runs differ.
fn difference(got: &Ran, want: &Ran) -> String {
    let lines = got.out.lines().zip(want.out.lines());
    let printed = match lines.enumerate().find(|(_, (a, b))| a != b) {
        Some((i, (a, b))) => format!("line {} is {a:?}, not {b:?}", i + 1),
        None => format!(
            "{} lines, not {}",
            got.out.lines().count(),
            want.out.lines().count()
        ),
    };
    format!(
        "{printed}; it ended with {} {:?}, not {} {:?}",
        got.code, got.err, want.code, want.err
    )
}

fn check_program(src: &str, stats: &mut Stats) -> Result<(), String> {
    let proj = project_from(src).map_err(|d| refused("that does not parse", &d, src))?;
    let diags = graft::check::check_project(&proj);
    if let Some(d) = diags.first() {
        return Err(refused("with errors", d, src));
    }
    let Some(want) = interp::interpret_full(&proj.items) else {
        stats.skipped_slow += 1;
        return Ok(());
    };
    let got = run_tier(src, false);
    let got_release = run_tier(src, true);
    stats.compared += 1;
    let calls = |items: &[graft::ast::Node]| -> usize { items.iter().map(pure_calls).sum() };
    let after = calls(&graft::optimize::program(&proj.items, "main"));
    stats.inlined += usize::from(after < calls(&proj.items));
    stats.trapped += usize::from(want.code == 101);
    stats.printed_lines += want.out.lines().count();
    // The functions of every type come first; what counts is the random part.
    let start = src.find("fn h0(").or_else(|| src.find("uses io {\n\n"));
    let random = &src[start.unwrap_or(0)..];
    for (count, (piece, _)) in stats.features.0.iter_mut().zip(FEATURES) {
        *count += usize::from(random.contains(piece));
    }
    if got != want {
        return Err(format!(
            "compiled code differs: {}",
            difference(&got, &want)
        ));
    }
    // Inlining moves code, so a release build may name another function; the
    // reason stays the same.
    if !got_release.same_but_place(&want) {
        let how = difference(&got_release, &want);
        return Err(format!("the release build differs: {how}"));
    }
    Ok(())
}

/// Checks one program. What goes wrong is reported in a line, with the program in a
/// file next to the test.
fn check_seed(seed: u64, stats: &mut Stats) -> Result<(), String> {
    let said = catch_unwind(AssertUnwindSafe(|| {
        let src = random_program::program(seed);
        let result = catch_unwind(AssertUnwindSafe(|| check_program(&src, stats)));
        (src, result)
    }));
    let (src, why) = match said {
        Ok((_, Ok(Ok(())))) => return Ok(()),
        Ok((src, Ok(Err(why)))) => (src, why),
        Ok((src, Err(_))) => (src, "something panicked".to_string()),
        Err(_) => return Err(format!("seed {seed}: the generator panicked")),
    };
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("seed-{seed}.gft"));
    std::fs::write(&file, src).expect("write the program");
    Err(format!("seed {seed}: {why}\n    {}", file.display()))
}

#[test]
fn compiled_code_matches_the_reference_interpreter() {
    // One program out of a file, for looking into a failure.
    if let Ok(file) = std::env::var("GRAFT_FUZZ_FILE") {
        let src = std::fs::read_to_string(file).expect("a program");
        let said = on_big_stack(move || check_program(&src, &mut Stats::default()));
        assert_eq!(said, Ok(()));
        return;
    }
    let cases = setting("GRAFT_FUZZ_CASES", 400);
    let first = first_seed();
    let next = std::sync::Arc::new(AtomicU64::new(0));
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    let workers: Vec<_> = (0..threads)
        .map(|_| {
            let next = next.clone();
            std::thread::spawn(move || {
                on_big_stack(move || {
                    let mut stats = Stats::default();
                    let mut failures = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= cases {
                            return (stats, failures);
                        }
                        let seed = first + i;
                        failures.extend(check_seed(seed, &mut stats).err());
                    }
                })
            })
        })
        .collect();
    let mut total = Stats::default();
    let mut failures = Vec::new();
    for worker in workers {
        let (s, f) = worker.join().expect("worker");
        total.compared += s.compared;
        total.skipped_slow += s.skipped_slow;
        total.trapped += s.trapped;
        total.printed_lines += s.printed_lines;
        total.inlined += s.inlined;
        for (sum, n) in total.features.0.iter_mut().zip(s.features.0) {
            *sum += n;
        }
        failures.extend(f);
    }
    let compared = total.compared.max(1);
    let shares: Vec<String> = FEATURES
        .iter()
        .zip(total.features.0)
        .map(|((piece, _), n)| format!("{piece:?} {}%", n * 100 / compared))
        .collect();
    println!(
        "differential: {} compared, {} too slow to interpret, {} ended in an error, {} lines compared, {} had a call inlined; {}",
        total.compared,
        total.skipped_slow,
        total.trapped,
        total.printed_lines,
        total.inlined,
        shares.join(", ")
    );
    failures.sort_by_key(String::len);
    assert!(
        failures.is_empty(),
        "{} of {cases} programs went wrong, such as:\n{}",
        failures.len(),
        failures[..failures.len().min(MOST_SHOWN)].join("\n")
    );
    assert!(
        total.compared * 10 >= cases as usize * 7,
        "too many programs were skipped to mean anything"
    );
    assert!(
        total.trapped * 10 <= compared * 4,
        "too many programs end in an error early"
    );
    if cases < 200 {
        return;
    }
    for ((piece, least), n) in FEATURES.iter().zip(total.features.0) {
        assert!(
            n * 100 >= compared * least,
            "too few programs have {piece:?} to mean anything"
        );
    }
    assert!(total.inlined * 100 >= compared * 20);
    assert!(total.printed_lines >= compared * 3);
}
