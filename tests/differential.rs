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
    chain_table, first_seed, interp, on_big_stack, project_from, project_from_rust, random_program,
    run_project, run_tier, rustc, setting, shrink, Ran,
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

/// The same for programs about chains, of which GRAFT_MOST_SHOWN can ask for more.
fn most_shown() -> usize {
    setting("GRAFT_MOST_SHOWN", MOST_SHOWN as u64) as usize
}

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
fn chain_failure(name: &str, src: &str, why: &str) -> String {
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.rs"));
    std::fs::write(&file, src).expect("write the program");
    format!("{name}: {why}\n    {}", file.display())
}

/// What the random program of a seed is called.
fn name_of(seed: u64, of: Use) -> String {
    format!("chain-{of:?}-{seed}").to_lowercase()
}

/// Runs `check` for the numbers below `count`, on several threads, and gives what it said in
/// order.
fn for_all<T: Send + 'static>(
    count: u64,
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
                        if i >= count {
                            return said;
                        }
                        said.push((i, check(i)));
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
    name: String,
    src: String,
    /// Why there is no tree to interpret, or what else went wrong.
    ran: Result<Ran, String>,
    /// Whether the checker refuses the order of the calls.
    is_refused: bool,
}

/// The code for a chain that the compiler has no loop for.
const NO_LOOP: &str = "E0408";

fn interpreted(name: String, src: String) -> Tried {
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
        name,
        src,
        ran,
        is_refused,
    }
}

const PANICKED: &str = "the interpreter panicked";

/// Whoever checks others has to be right: the interpreter must print of every program what
/// `rustc` makes it print, now or when `rustc_ran` was written. Programs that the checker has no tree for are left out, which may be
/// `most_unknown` in a hundred.
fn interpreter_agrees_with_rustc(what: &str, tried: Vec<Tried>, most_unknown: usize) {
    let count = tried.len();
    let printed = |t: &Tried| {
        let ran = t.ran.as_ref().ok()?;
        Some(rustc::Printed {
            out: ran.out.clone(),
            panicked: ran.code == 101,
        })
    };
    let file = what.replace(' ', "-").to_lowercase();
    let known = rustc::Known::read(&file);
    let is_new = |t: &&Tried| !known.confirms(&t.src, printed(t).as_ref());
    let new: Vec<&Tried> = tried.iter().filter(is_new).collect();
    let texts: Vec<String> = new.iter().map(|t| t.src.clone()).collect();
    let made = rustc::run_all(&format!("rustc-{file}"), &texts);
    let mut wrong = Vec::new();
    let mut fails = |t: &Tried, why: &str| wrong.push(chain_failure(&t.name, &t.src, why));
    for (t, want) in new.iter().zip(&made) {
        match (printed(t), want) {
            (_, Err(why)) => fails(t, &format!("this is no program for rustc: {why}")),
            (Some(got), Ok(want)) if got != *want => fails(
                t,
                &format!("the interpreter prints\n{got:?}\nand rustc's program\n{want:?}"),
            ),
            _ => {}
        }
    }
    let mut why_not = Vec::new();
    for t in &tried {
        match &t.ran {
            Err(why) if why == PANICKED => fails(t, why),
            Err(why) => why_not.push(chain_failure(&t.name, &t.src, why)),
            Ok(_) => {}
        }
    }
    let panicked = |t: &&Tried| printed(t).is_some_and(|p| p.panicked);
    println!(
        "{what}: {} of {count} compared with rustc, {} of these programs made just now, {} ended in an error, {} refused for their order; not compared:\n{}",
        count - why_not.len(),
        new.len(),
        tried.iter().filter(panicked).count(),
        tried.iter().filter(|t| t.is_refused).count(),
        why_not.join("\n")
    );
    assert!(
        wrong.is_empty(),
        "{} programs are interpreted wrong, such as:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(most_shown())].join("\n")
    );
    // A chain that the compiler has no loop for is refused, some already where it is read. That is
    // no gap of the generator, but a quarter of the programs has to be compared all the same.
    let is_gap = |t: &&Tried| t.ran.is_err() && !t.is_refused;
    let gaps = tried.iter().filter(is_gap).count();
    let compared = count - why_not.len();
    // A few seeds that somebody looks into say nothing about all of them.
    assert!(
        count < 100 || gaps * 100 <= count * most_unknown && compared * 4 >= count,
        "too few programs can be compared: {compared} of {count}, {gaps} for no good reason"
    );
    if rustc::is_asked_again() {
        let ran = new.iter().zip(&made);
        known.write(ran.filter_map(|(t, p)| Some((t.src.as_str(), p.as_ref().ok()?))));
    }
}

fn random_chains_are_interpreted_right(of: Use, most_unknown: usize) {
    let cases = setting("GRAFT_RUSTC_CASES", 200);
    let tried = for_all(cases, move |i| {
        let seed = first_seed() + i;
        interpreted(name_of(seed, of), random_chain::program(seed, of))
    });
    interpreter_agrees_with_rustc(&format!("{of:?} chains"), tried, most_unknown);
}

#[test]
fn chains_are_interpreted_as_rustc_runs_them() {
    random_chains_are_interpreted_right(Use::Direct, 2);
}

#[test]
fn kept_chains_are_interpreted_as_rustc_runs_them() {
    random_chains_are_interpreted_right(Use::Kept, 40);
}

/// One bad program must not keep the others from being compared.
#[test]
fn a_program_that_rustc_refuses_is_left_out_alone() {
    let printing = |x: &str| format!("fn main() {{\n    println!(\"{{}}\", {x});\n}}\n");
    let programs = ["1 + 1", "\"a\" * 2", "[1, 2].iter().len()", "2 + no"].map(printing);
    let said = rustc::run_all("rustc-refuses", &programs);
    let printed = |i: usize| said[i].as_ref().map(|p| p.out.as_str());
    assert_eq!((printed(0), printed(2)), (Ok("2\n"), Ok("2\n")));
    let refused = |i: usize| printed(i).is_err_and(|why| why.starts_with("error"));
    assert!(refused(1) && refused(3), "{said:?}");
}

/// What the generator turns into something else in silence would never be compared.
#[test]
fn random_chains_have_every_end_behind_a_list() {
    let all: String = (0..1500)
        .map(|seed| random_chain::program(seed, Use::Direct))
        .collect();
    for end in [
        "collect::<Option<",
        "collect::<Result<",
        "sum::<Option<",
        ".len()",
        ".try_fold(",
        ".rposition(",
        ".max_by_key(",
        ".partition(",
    ] {
        let has_it = |l: &&str| l.contains(".iter()") && l.contains(end);
        let count = all.lines().filter(has_it).count();
        assert!(
            count >= 10,
            "`{end}` stands only {count} times behind a list"
        );
    }
}

/// `impl Iterator` says that somebody can ask from the front, and nothing else.
#[test]
fn random_chains_from_functions_are_asked_from_the_front() {
    for seed in 0..5000 {
        let src = random_chain::program(seed, Use::Kept);
        for line in src.lines().filter(|l| !l.starts_with("fn made")) {
            let Some((_, after)) = line.split_once("made") else {
                continue;
            };
            let steps = after.split(".collect::<Vec<_>>().into_iter()").next();
            let of_both = [".rev()", ".next_back()", ".rposition("];
            let is_wrong = |s: &str| of_both.iter().any(|f| s.contains(f));
            assert!(!steps.is_some_and(is_wrong), "seed {seed}: {line}");
        }
    }
}
fn table_is_interpreted_right(what: &'static str, table: fn() -> Vec<chain_table::Tabled>) {
    let count = table().len() as u64;
    let rows = std::sync::Arc::new(table());
    let tried = for_all(count, move |i| {
        let row = &rows[i as usize];
        let src = format!("// {}\n{}", row.about.replace('\n', " "), row.src);
        interpreted(format!("{}-{i}", what.replace(' ', "-")), src)
    });
    interpreter_agrees_with_rustc(what, tried, 10);
}

#[test]
fn every_step_of_a_chain_is_interpreted_as_rustc_runs_it() {
    table_is_interpreted_right("every step", chain_table::single_steps);
}

#[test]
fn steps_behind_each_other_are_interpreted_as_rustc_runs_them() {
    // One pair of four each time; `GRAFT_EVERY_PAIR=1` is for all of them.
    let some = || {
        let every = setting("GRAFT_EVERY_PAIR", 4) as usize;
        chain_table::pairs_of_steps()
            .into_iter()
            .step_by(every)
            .collect()
    };
    table_is_interpreted_right("pairs of steps", some);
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
    format!(
        "{}\n{small}",
        chain_failure(&name_of(seed, of), &small, why)
    )
}
fn compiled_chains_agree(of: Use) {
    if !of.is_on() {
        println!("{of:?} chains are switched off in `random_chain.rs`");
        return;
    }
    let cases = setting("GRAFT_CHAIN_CASES", 200);
    let all = for_all(cases, move |i| {
        let src = random_chain::program(first_seed() + i, of);
        check_chains(&src, &[false, true], CHAIN_DEADLINE)
    });
    let compared = all.iter().filter(|r| !matches!(r, Ok(false))).count();
    println!("{of:?} chains: {compared} of {cases} programs compared, the others are refused");
    let mut wrong: Vec<(u64, (bool, String))> = (first_seed()..)
        .zip(all)
        .filter_map(|(seed, r)| Some((seed, r.err()?)))
        .collect();
    let count = wrong.len();
    wrong.truncate(most_shown());
    let said = for_all(wrong.len() as u64, move |at| {
        let (seed, (release, why)) = &wrong[at as usize];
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
