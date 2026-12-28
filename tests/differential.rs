//! Differential test: random programs are compiled to real executables and run,
//! and the output and exit code must equal the reference interpreter's.
#![cfg(windows)]

mod common;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};

use common::{interp, project_from, random_program, run_tier};

#[derive(Default)]
struct Stats {
    compared: u64,
    skipped_slow: u64,
    trapped: u64,
    printed_lines: u64,
    with_arrays: u64,
    with_text: u64,
    with_borrows: u64,
    with_structs: u64,
    with_struct_results: u64,
    with_struct_aliasing: u64,
    with_vecs: u64,
    with_vec_moves: u64,
    with_vec_branch_moves: u64,
    with_strs: u64,
    with_str_moves: u64,
    with_str_branch_moves: u64,
    with_pure_helpers: u64,
    with_bool_helpers: u64,
    with_tail_calls: u64,
    with_inlined_calls: u64,
}

/// Calls of the generator's pure helpers (`h0`, `hb1`, ...) in a tree.
fn pure_helper_calls(n: &graft::ast::Node) -> usize {
    let is_helper = n.kind == graft::ast::Kind::Call
        && (n.val.starts_with("hb") || n.val.starts_with('h'))
        && n.val.ends_with(|c: char| c.is_ascii_digit());
    usize::from(is_helper) + n.kids.iter().map(pure_helper_calls).sum::<usize>()
}

/// Whether a program has at least one struct local that the random code made.
fn declares_struct_local(src: &str) -> bool {
    src.lines().any(|l| {
        let l = l.trim_start();
        ["let s", "let mut s", "let g", "let mut g"]
            .iter()
            .any(|p| l.starts_with(p) && l[p.len()..].starts_with(|c: char| c.is_ascii_digit()))
    })
}

/// Whether a program has at least one vec local that the random code made.
fn declares_vec_local(src: &str) -> bool {
    src.lines().any(|l| {
        let l = l.trim_start();
        l.starts_with("let mut w")
            && l["let mut w".len()..].starts_with(|c: char| c.is_ascii_digit())
    })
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
    let Some(want) = interp::interpret_full(&proj.items) else {
        stats.skipped_slow += 1;
        return Ok(());
    };
    let got = run_tier(&src, false);
    let got_release = run_tier(&src, true);
    stats.compared += 1;
    let before: usize = proj.items.iter().map(pure_helper_calls).sum();
    let after: usize = graft::optimize::program(&proj.items)
        .iter()
        .map(pure_helper_calls)
        .sum();
    stats.with_inlined_calls += u64::from(after < before);
    stats.with_pure_helpers += u64::from(src.contains("fn h0(") || src.contains("fn hb0("));
    stats.with_bool_helpers += u64::from(src.contains("fn hb"));
    stats.with_tail_calls += u64::from((0..4).any(|i| src.contains(&format!("fn r{i}("))));
    stats.trapped += u64::from(want.code == 101);
    stats.with_arrays += u64::from(src.contains("let a") || src.contains("let mut a"));
    stats.with_text += u64::from(src.contains("print_text(\"") || src.contains("byte_at(\""));
    stats.with_borrows += u64::from(
        ["(&a", "(&mut a", "(&w", "(&mut w"]
            .iter()
            .any(|b| src.contains(b)),
    );
    stats.with_vecs += u64::from(declares_vec_local(&src));
    stats.with_vec_moves +=
        u64::from(src.contains("(w") && (src.contains("eat_vec(w") || src.contains("= grow(w")));
    stats.with_vec_branch_moves += u64::from(src.contains("{\nprint(eat_vec(w"));
    stats.with_strs += u64::from(src.contains("let mut q"));
    stats.with_str_moves += u64::from(src.contains("eat_str(q") || src.contains("show_str(q"));
    stats.with_str_branch_moves += u64::from(src.contains("{\nshow_str(q"));
    stats.with_structs += u64::from(declares_struct_local(&src));
    stats.with_struct_results += u64::from(
        [
            "= mk_pt(",
            "= swap_pt(",
            "= add_pt(",
            "= mk_seg(",
            "= flip(",
        ]
        .iter()
        .any(|c| src.contains(c)),
    );
    stats.with_struct_aliasing += u64::from(src.contains("{ x: s") || src.contains("a: g"));
    stats.printed_lines += want.out.lines().count() as u64;
    if got != want {
        return Err(format!(
            "seed {seed}: compiled code gave {got:?} but the interpreter says {want:?}\n{src}"
        ));
    }
    // Inlining moves code, so a release build may name another function; the
    // reason stays the same.
    if !got_release.same_but_place(&want) {
        return Err(format!(
            "seed {seed}: the release build gave {got_release:?} but the interpreter says {want:?}\n{src}"
        ));
    }
    Ok(())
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
        total.with_structs += s.with_structs;
        total.with_struct_results += s.with_struct_results;
        total.with_struct_aliasing += s.with_struct_aliasing;
        total.with_vecs += s.with_vecs;
        total.with_vec_moves += s.with_vec_moves;
        total.with_vec_branch_moves += s.with_vec_branch_moves;
        total.with_strs += s.with_strs;
        total.with_str_moves += s.with_str_moves;
        total.with_str_branch_moves += s.with_str_branch_moves;
        total.with_pure_helpers += s.with_pure_helpers;
        total.with_bool_helpers += s.with_bool_helpers;
        total.with_tail_calls += s.with_tail_calls;
        total.with_inlined_calls += s.with_inlined_calls;
        failures.extend(f);
    }
    println!(
        "differential: {} compared, {} too slow to interpret, {} ended in a trap, {} lines compared; {} use arrays, {} use text, {} borrow arrays, {} declare structs, {} bind struct results, {} read structs they assign; {} declare vecs, {} move them, {} move them on both sides of an if; {} declare strings, {} move them, {} move them on both sides of an if; {} have pure helpers, {} of them boolean, {} recurse on themselves; {} have a helper call inlined",
        total.compared,
        total.skipped_slow,
        total.trapped,
        total.printed_lines,
        total.with_arrays,
        total.with_text,
        total.with_borrows,
        total.with_structs,
        total.with_struct_results,
        total.with_struct_aliasing,
        total.with_vecs,
        total.with_vec_moves,
        total.with_vec_branch_moves,
        total.with_strs,
        total.with_str_moves,
        total.with_str_branch_moves,
        total.with_pure_helpers,
        total.with_bool_helpers,
        total.with_tail_calls,
        total.with_inlined_calls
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
        total.with_structs * 10 >= total.compared * 6
            && total.with_struct_results * 10 >= total.compared * 3
            && total.with_struct_aliasing * 10 >= total.compared,
        "the generator no longer exercises structs"
    );
    assert!(
        total.with_vecs * 10 >= total.compared * 5
            && total.with_vec_moves * 100 >= total.compared * 15
            && total.with_vec_branch_moves * 100 >= total.compared * 4,
        "the generator no longer exercises vecs and their moves"
    );
    assert!(
        total.with_strs * 10 >= total.compared * 5
            && total.with_str_moves * 100 >= total.compared * 10
            && total.with_str_branch_moves * 100 >= total.compared * 4,
        "the generator no longer exercises strings and their moves"
    );
    assert!(
        total.with_pure_helpers * 100 >= total.compared * 60
            && total.with_bool_helpers * 100 >= total.compared * 20
            && total.with_tail_calls * 100 >= total.compared * 25
            && total.with_inlined_calls * 100 >= total.compared * 30,
        "the generator no longer exercises inlining and tail calls"
    );
    assert!(
        total.printed_lines >= total.compared * 3,
        "programs print too little to compare"
    );
}
