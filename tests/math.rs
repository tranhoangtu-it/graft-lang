//! The functions of `f64` that have no exact answer, compared with answers of 60 digits
//! (see `math/answers.py`) and, for the special numbers, with those of Rust.

mod common;

use std::collections::BTreeMap;

use common::{linux, Ran};
use graft::link::Os;
use graft::runner::Input;

const CHECK: &str = include_str!("math/check.gft");
const ANSWERS: &str = include_str!("math/answers.txt");
const FUNCTIONS: usize = 12;

/// Numbers whose results are special, or lie at the edge of a case.
const SPECIAL: [f64; 26] = [
    0.0,
    -0.0,
    1.0,
    -1.0,
    2.0,
    -2.0,
    3.0,
    -3.0,
    0.5,
    -0.5,
    1.5,
    -2.5,
    5e-324,
    -5e-324,
    f64::MIN_POSITIVE,
    f64::MAX,
    f64::MIN,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
    9007199254740991.0,
    -9007199254740993.0,
    4503599627370497.5,
    1e300,
    -1e300,
    0.9999999999999999,
];

type OfOne = fn(f64) -> f64;
type OfTwo = fn(f64, f64) -> f64;

fn special_cases() -> String {
    let one: [(&str, OfOne); 10] = [
        ("exp", f64::exp),
        ("ln", f64::ln),
        ("log2", f64::log2),
        ("log10", f64::log10),
        ("sin", f64::sin),
        ("cos", f64::cos),
        ("tan", f64::tan),
        ("asin", f64::asin),
        ("acos", f64::acos),
        ("atan", f64::atan),
    ];
    let two: [(&str, OfTwo); 2] = [("atan2", f64::atan2), ("pow", f64::powf)];
    let mut out = String::new();
    let mut add = |name: &str, x: f64, y: f64, answer: f64| {
        let [x, y, answer] = [x, y, answer].map(|n| n.to_bits() as i64);
        out += &format!("{name} {x} {y} {answer}\n");
    };
    for x in SPECIAL {
        for (name, f) in one {
            add(name, x, 0.0, f(x));
        }
        for (name, f) in two {
            for y in SPECIAL {
                add(name, x, y, f(x, y));
            }
        }
    }
    out
}

/// Runs the program that compares, on this system and on Linux.
fn compare(tag: &str, cases: &str) -> Vec<Ran> {
    let mut ran = Vec::new();
    for release in [false, true] {
        let image = |os| {
            let built = if release {
                common::compile_release_for(os, CHECK)
            } else {
                common::compile_for(os, CHECK)
            };
            built.unwrap_or_else(|d| panic!("{}", d[0].to_human()))
        };
        if cfg!(windows) {
            let dir = common::scratch_dir(tag);
            let exe = dir.join("check.exe");
            std::fs::write(&exe, image(Os::Windows)).expect("write the program");
            let input = Input {
                stdin: cases.to_string(),
                ..Input::default()
            };
            ran.push(common::run_exe(&exe, &input));
            let _ = std::fs::remove_dir_all(&dir);
        }
        if linux::available() {
            let job = linux::Job {
                image: image(Os::Linux),
                stdin: cases.to_string(),
            };
            ran.extend(linux::run_jobs(&[job], None));
        }
    }
    ran
}

fn no_result_is_further_off(tag: &str, cases: &str, limit: i64) {
    let mut per_function: BTreeMap<&str, usize> = BTreeMap::new();
    for line in cases.lines() {
        let name = line.split(' ').next().expect("a name");
        *per_function.entry(name).or_default() += 1;
    }
    assert_eq!(per_function.len(), FUNCTIONS);
    for ran in compare(tag, cases) {
        assert_eq!((ran.err.as_str(), ran.code), ("", 0));
        assert_eq!(ran.out.lines().count(), FUNCTIONS, "{}", ran.out);
        for line in ran.out.lines() {
            let parts: Vec<&str> = line.split(' ').collect();
            assert_eq!(parts[1].parse(), Ok(per_function[parts[0]]), "{line}");
            let off: i64 = parts[2].parse().expect("a distance");
            assert!(off <= limit, "{line}");
        }
    }
}

#[test]
fn results_are_the_closest_number_or_the_one_beside_it() {
    no_result_is_further_off("math", ANSWERS, 1);
}

#[test]
fn special_numbers_give_what_they_give_elsewhere() {
    // Rust asks the system, which can be off by one itself.
    no_result_is_further_off("special", &special_cases(), 2);
}
