//! Differential test: random programs are compiled to real executables and run,
//! and the output and exit code must equal the reference interpreter's.
#![cfg(windows)]

mod common;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};

use common::{interp, project_from, random_program, run};

#[derive(Default)]
struct Stats {
    compared: u64,
    skipped_slow: u64,
    trapped: u64,
    printed_lines: u64,
    with_arrays: u64,
    with_text: u64,
    with_borrows: u64,
}

fn check_seed(seed: u64, stats: &mut Stats) -> Result<(), String> {
    let src = random_program::program(seed);
    let proj = project_from(&src).map_err(|d| {
        format!(
            "seed {seed}: generator made unparsable code: {}\n{src}",
            d.to_human()
        )
    })?;
    let diags = graft::check::check_project(&proj);
    if !diags.is_empty() {
        let first = diags[0].to_human();
        return Err(format!(
            "seed {seed}: generator made ill-typed code: {first}\n{src}"
        ));
    }
    let Some(want) = interp::interpret(&proj.items) else {
        stats.skipped_slow += 1;
        return Ok(());
    };
    let got = run(&src);
    stats.compared += 1;
    stats.trapped += u64::from(want.1 == 101);
    stats.with_arrays += u64::from(src.contains("let a") || src.contains("let mut a"));
    stats.with_text += u64::from(src.contains("print_text(\"") || src.contains("byte_at(\""));
    stats.with_borrows += u64::from(src.contains("(&a") || src.contains("(&mut a"));
    stats.printed_lines += want.0.lines().count() as u64;
    if got == want {
        Ok(())
    } else {
        Err(format!(
            "seed {seed}: compiled code printed {:?} (exit {}) but the interpreter says {:?} (exit {})\n{src}",
            got.0, got.1, want.0, want.1
        ))
    }
}

#[test]
fn compiled_code_matches_the_reference_interpreter() {
    let cases: u64 = std::env::var("GRAFT_FUZZ_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    let first: u64 = std::env::var("GRAFT_FUZZ_FIRST_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let next = AtomicU64::new(0);
    let results: Vec<(Stats, Vec<String>)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                s.spawn(|| {
                    let mut stats = Stats::default();
                    let mut failures = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= cases {
                            break;
                        }
                        let seed = first + i;
                        let outcome =
                            catch_unwind(AssertUnwindSafe(|| check_seed(seed, &mut stats)));
                        match outcome {
                            Ok(Ok(())) => {}
                            Ok(Err(e)) => failures.push(e),
                            Err(_) => failures.push(format!("seed {seed}: panicked")),
                        }
                    }
                    (stats, failures)
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|w| w.join().expect("worker"))
            .collect()
    });
    let mut total = Stats::default();
    let mut failures = Vec::new();
    for (s, f) in results {
        total.compared += s.compared;
        total.skipped_slow += s.skipped_slow;
        total.trapped += s.trapped;
        total.printed_lines += s.printed_lines;
        total.with_arrays += s.with_arrays;
        total.with_text += s.with_text;
        total.with_borrows += s.with_borrows;
        failures.extend(f);
    }
    println!(
        "differential: {} compared, {} too slow to interpret, {} ended in a trap, {} lines compared; {} use arrays, {} use text, {} borrow arrays",
        total.compared,
        total.skipped_slow,
        total.trapped,
        total.printed_lines,
        total.with_arrays,
        total.with_text,
        total.with_borrows
    );
    assert!(
        failures.is_empty(),
        "{} of {cases} programs disagree; first:\n{}",
        failures.len(),
        failures.first().map_or("", String::as_str)
    );
    assert!(
        total.compared * 10 >= cases * 7,
        "too many programs were skipped to mean anything"
    );
    assert!(
        total.trapped * 10 <= total.compared * 4,
        "too many programs trap early"
    );
    assert!(
        total.with_arrays * 10 >= total.compared * 4
            && total.with_text * 10 >= total.compared * 3
            && total.with_borrows * 10 >= total.compared * 2,
        "the generator no longer exercises arrays, text and borrows"
    );
    assert!(
        total.printed_lines >= total.compared * 3,
        "programs print too little to compare"
    );
}
