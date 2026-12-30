//! Differential test: random programs are compiled to real executables and run, and
//! what they print, report and end with must equal what the reference interpreter
//! says.
#![cfg(windows)]

mod common;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use common::random_chain::{self, Use};
use common::{
    first_seed, interp, on_big_stack, project_from, project_from_rust, random_program, run_project,
    run_tier, rustc, setting, shrink, Ran,
};

/// What the programs must keep on doing, by a piece of source that shows it, and how
/// many in a hundred at least. That is far below what is usual, since other programs are
/// tried each time.
const FEATURES: [(&str, usize); 46] = [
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
    // Chains whose functions print, which `random_chain.rs` switches on.
    ("print(\"step ", 0),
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
    features: Counts,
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
    stats.trapped += usize::from(want.code == 101);
    stats.printed_lines += want.out.lines().count();
    // The functions of every type come first; what counts is the random part.
    let start = src.find("fn h0(").or_else(|| src.find("uses io {\n\n"));
    let random = &src[start.unwrap_or(0)..];
    for (count, (piece, _)) in stats.features.0.iter_mut().zip(FEATURES) {
        *count += usize::from(random.contains(piece));
    }
    // Where several functions of a chain can end the program, another one may do it, as long as
    // everything that was printed before is the same.
    let is_other = |got: &Ran| match Use::Direct.is_on() && want.code == 101 {
        true => (&got.out, got.code) != (&want.out, want.code),
        false => *got != want,
    };
    if is_other(&got) {
        return Err(format!(
            "compiled code differs: {}",
            difference(&got, &want)
        ));
    }
    if is_other(&got_release) {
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
        "differential: {} compared, {} too slow to interpret, {} ended in an error, {} lines compared; {}",
        total.compared,
        total.skipped_slow,
        total.trapped,
        total.printed_lines,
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
    assert!(total.printed_lines >= compared * 3);
}

/// Writes a program down that went wrong and says why.
fn chain_failure(seed: u64, of: Use, src: &str, why: &str) -> String {
    let name = format!("chain-{of:?}-{seed}.rs").to_lowercase();
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&file, src).expect("write the program");
    format!("seed {seed} {of:?}: {why}\n    {}", file.display())
}

/// Runs `check` for every seed, on several threads, and gives what it said in order.
fn for_seeds<T: Send + 'static>(
    cases: u64,
    check: impl Fn(u64) -> T + Send + Sync + 'static,
) -> Vec<T> {
    let next = std::sync::Arc::new(AtomicU64::new(0));
    let check = std::sync::Arc::new(check);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    let workers: Vec<_> = (0..threads)
        .map(|_| {
            let (next, check) = (next.clone(), check.clone());
            std::thread::spawn(move || {
                on_big_stack(move || {
                    let mut said = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= cases {
                            return said;
                        }
                        said.push((i, check(first_seed() + i)));
                    }
                })
            })
        })
        .collect();
    let said = workers
        .into_iter()
        .map(|w| w.join().expect("a thread ends"));
    let mut said: Vec<(u64, T)> = said.flatten().collect();
    said.sort_by_key(|(i, _)| *i);
    said.into_iter().map(|(_, t)| t).collect()
}

/// A program about chains and what the interpreter says it does.
struct Tried {
    seed: u64,
    src: String,
    /// Why there is no tree to interpret, or what else went wrong.
    ran: Result<Ran, String>,
    /// Whether the checker refuses the order of the calls.
    is_refused: bool,
}

/// The code for a chain that the compiler has no loop for.
const NO_LOOP: &str = "E0408";

fn interpreted(seed: u64, of: Use) -> Tried {
    let src = random_chain::program(seed, of);
    let first = |all: &[graft::diag::Diagnostic]| format!("{} {}", all[0].code, all[0].message);
    let tried = catch_unwind(AssertUnwindSafe(|| match project_from_rust(&src) {
        Err(why) => (Err(first(&why)), why[0].code == NO_LOOP),
        // The tree has its types, so it can be interpreted all the same.
        Ok((p, left)) if left.iter().all(|d| d.code == NO_LOOP) => {
            let ran = interp::interpret_rust(&p.items);
            (
                ran.ok_or("too slow to interpret".to_string()),
                !left.is_empty(),
            )
        }
        Ok((_, left)) => (Err(first(&left)), false),
    }));
    let (ran, is_refused) = tried.unwrap_or_else(|_| (Err(PANICKED.to_string()), false));
    Tried {
        seed,
        src,
        ran,
        is_refused,
    }
}

const PANICKED: &str = "the interpreter panicked";

/// Whoever checks others has to be right: the interpreter must print of every program what
/// `rustc` makes it print. Programs that the checker has no tree for are left out.
fn interpreter_agrees_with_rustc(of: Use, cases: u64) {
    let tried = for_seeds(cases, move |seed| interpreted(seed, of));
    let (known, unknown): (Vec<_>, Vec<_>) = tried.into_iter().partition(|t| t.ran.is_ok());
    let texts: Vec<String> = known.iter().map(|t| t.src.clone()).collect();
    let printed = rustc::run_all(&format!("rustc-{of:?}"), &texts);
    let mut wrong = Vec::new();
    for (t, want) in known.iter().zip(&printed) {
        let ran = t.ran.as_ref().expect("it is known");
        let got = rustc::Printed {
            out: ran.out.clone(),
            panicked: ran.code == 101,
        };
        if got != *want {
            let why = format!("the interpreter prints\n{got:?}\nand rustc's program\n{want:?}");
            wrong.push(chain_failure(t.seed, of, &t.src, &why));
        }
    }
    let mut why_not = Vec::new();
    for t in &unknown {
        let why = t.ran.as_ref().expect_err("it is unknown");
        let failure = chain_failure(t.seed, of, &t.src, why);
        match why == PANICKED {
            true => wrong.push(failure),
            false => why_not.push(failure),
        }
    }
    println!(
        "{of:?} chains: {} of {cases} compared with rustc, {} of them ended in an error, {} refused for their order; not compared:\n{}",
        known.len(),
        printed.iter().filter(|p| p.panicked).count(),
        known.iter().filter(|t| t.is_refused).count(),
        why_not.join("\n")
    );
    assert!(
        wrong.is_empty(),
        "{} programs are interpreted wrong, such as:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(MOST_SHOWN)].join("\n")
    );
    assert!(
        known.len() as u64 * 10 >= cases * 3,
        "too few programs can be compared"
    );
}
#[test]
fn chains_are_interpreted_as_rustc_runs_them() {
    let cases = setting("GRAFT_RUSTC_CASES", 40);
    interpreter_agrees_with_rustc(Use::Direct, cases);
}

#[test]
fn kept_chains_are_interpreted_as_rustc_runs_them() {
    let cases = setting("GRAFT_RUSTC_CASES", 40);
    interpreter_agrees_with_rustc(Use::Kept, cases);
}
/// How long a program about chains may run. All of them are done in no time, and one that goes on
/// making a list without an end takes a lot of memory until it is stopped.
const CHAIN_DEADLINE: Duration = Duration::from_secs(5);

/// Compares what a program about chains does in some builds with what the interpreter says.
/// `Ok` says whether there was something to compare: the checker may refuse a program.
fn check_chains(src: &str, builds: &[bool], deadline: Duration) -> Result<bool, (bool, String)> {
    let proj = match project_from_rust(src) {
        Ok((proj, left)) if left.is_empty() => proj,
        _ => return Ok(false),
    };
    let Some(want) = interp::interpret_rust(&proj.items) else {
        return Ok(false);
    };
    for release in builds.iter().copied() {
        let what = if release {
            "the release build"
        } else {
            "compiled code"
        };
        let run = || run_project(&proj, release, deadline);
        let why = match catch_unwind(AssertUnwindSafe(run)) {
            Err(_) => "does not build".to_string(),
            Ok(None) => format!("does not end; the interpreter does with {}", want.code),
            // Where several functions of a chain can end the program, another one may do it, as
            // long as everything that was printed before is the same.
            Ok(Some(got)) if (&got.out, got.code) != (&want.out, want.code) => {
                format!("differs: {}", difference(&got, &want))
            }
            Ok(Some(_)) => continue,
        };
        return Err((release, format!("{what} {why}")));
    }
    Ok(true)
}

/// Says why a program went wrong and shows the few lines of it that go wrong as well.
fn cut_down(seed: u64, of: Use, release: bool, why: &str) -> String {
    let short = Duration::from_secs(2);
    let try_it = |src: &str| {
        let said = catch_unwind(AssertUnwindSafe(|| check_chains(src, &[release], short)));
        said.ok()?.err().map(|(_, why)| why)
    };
    let src = random_chain::program(seed, of);
    // On a busy machine a program that is right can be late, which must not lead astray.
    let never_ends = |why: &str| why.contains("does not end");
    let fails = |src: &str| try_it(src).is_some_and(|now| never_ends(&now) == never_ends(why));
    let small = shrink::shrink(&src, fails);
    let what = try_it(&small).unwrap_or_default().replace('\n', " ");
    let small = format!("// Seed {seed}: {what}\n{small}");
    format!("{}\n{small}", chain_failure(seed, of, &small, why))
}
fn compiled_chains_agree(of: Use) {
    if !of.is_on() {
        println!("{of:?} chains are switched off in `random_chain.rs`");
        return;
    }
    let cases = setting("GRAFT_CHAIN_CASES", 200);
    let all = for_seeds(cases, move |seed| {
        let src = random_chain::program(seed, of);
        check_chains(&src, &[false, true], CHAIN_DEADLINE)
    });
    let compared = all.iter().filter(|r| !matches!(r, Ok(false))).count();
    println!("{of:?} chains: {compared} of {cases} programs compared, the others are refused");
    let mut wrong: Vec<(u64, (bool, String))> = (first_seed()..)
        .zip(all)
        .filter_map(|(seed, r)| Some((seed, r.err()?)))
        .collect();
    let count = wrong.len();
    wrong.truncate(setting("GRAFT_MOST_SHOWN", MOST_SHOWN as u64) as usize);
    let shown = wrong.len() as u64;
    let said = for_seeds(shown, move |at| {
        let (seed, (release, why)) = &wrong[(at - first_seed()) as usize];
        cut_down(*seed, of, *release, why)
    });
    assert!(
        count == 0,
        "{count} of {compared} programs about chains went wrong, such as:\n{}",
        said.join("\n")
    );
    assert!(compared as u64 * 2 >= cases, "too many are refused");
}
#[test]
fn compiled_chains_match_the_reference_interpreter() {
    compiled_chains_agree(Use::Direct);
}

#[test]
fn compiled_chains_that_are_kept_match_the_reference_interpreter() {
    compiled_chains_agree(Use::Kept);
}
