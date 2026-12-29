//! The functions of `f64` that have no exact answer, compared with answers of 60 digits
//! (see `math/answers.py`) and, for the special numbers and for powers, with those of Rust.

mod common;

use std::collections::BTreeMap;

const CHECK: &str = include_str!("math/check.gft");
const FUSED: &str = include_str!("math/fused.gft");
const ANSWERS: &str = include_str!("math/answers.txt");
const CLOSEST: &str = include_str!("math/closest.txt");
const RUST_POWERS: &str = include_str!("math/rust_powers.txt");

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
    let one: [(&str, OfOne); 11] = [
        ("exp", f64::exp),
        ("exp2", f64::exp2),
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

/// Runs the cases of `functions` functions, none of whose results may be more than
/// `limit` numbers away from the answer.
fn no_result_is_further_off(tag: &str, cases: &str, functions: usize, limit: i64) {
    let mut per_function: BTreeMap<&str, usize> = BTreeMap::new();
    for line in cases.lines() {
        let name = line.split(' ').next().expect("a name");
        *per_function.entry(name).or_default() += 1;
    }
    assert_eq!(per_function.len(), functions);
    for ran in common::run_everywhere(tag, CHECK, cases) {
        assert_eq!((ran.err.as_str(), ran.code), ("", 0));
        assert_eq!(ran.out.lines().count(), functions, "{}", ran.out);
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
    no_result_is_further_off("math", ANSWERS, 12, 1);
}

#[test]
fn powers_and_logarithms_are_the_closest_number() {
    no_result_is_further_off("closest", CLOSEST, 7, 0);
}

#[test]
fn powers_have_the_bits_they_have_in_rust() {
    assert!(RUST_POWERS.lines().count() > 500);
    no_result_is_further_off("powers", RUST_POWERS, 1, 0);
}

#[test]
fn special_numbers_give_what_they_give_elsewhere() {
    // Rust asks the system, which can be off by one itself.
    no_result_is_further_off("special", &special_cases(), 13, 2);
}

/// Products and sums that a second rounding gets wrong: a sum that takes the product
/// away again and leaves what the product rounded off, one that ends in the middle
/// between two numbers, and numbers of many sizes against each other.
fn fused_cases() -> Vec<[f64; 3]> {
    let mut seed: u64 = 88172645463325252;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mantissa = (1u64 << 52) - 1;
    let unit = f64::EPSILON;
    let mut cases = Vec::new();
    for i in 0..300 {
        let [a, b, c] = [next(), next(), next()];
        let x = f64::from_bits(a & mantissa | (983 + a % 80) << 52 | (b >> 63) << 63);
        let y = f64::from_bits(b & mantissa | (983 + (b >> 8) % 80) << 52 | (c >> 63) << 63);
        let product = x * y;
        let z = match i % 5 {
            0 => -product,
            1 => f64::from_bits((-product).to_bits() + c % 5 - 2),
            2 => f64::from_bits(c & mantissa | (903 + c % 240) << 52 | (a >> 62 & 1) << 63),
            3 => -product * (1.0 + (c % 1000) as f64 / 1048576.0),
            _ => (c % 4096) as f64 / 64.0 - 32.0,
        };
        cases.push([x, y, z]);
        let near = |n: u64| 1.0 + (n % 64) as f64 * unit;
        let half = ((c % 64) as f64 - 32.0) * unit / 2.0;
        cases.push([near(a), near(b), half]);
        cases.push([near(a), -near(b), 1.0 + half]);
    }
    cases
}

#[test]
fn a_product_and_a_sum_are_rounded_once() {
    let cases = fused_cases();
    let bits = |n: f64| (n.to_bits() as i64).to_string();
    let lines: Vec<String> = cases.iter().map(|c| c.map(bits).join(" ")).collect();
    let answers: Vec<String> = cases
        .iter()
        .map(|[x, y, z]| bits(x.mul_add(*y, *z)))
        .collect();
    // The plain product and sum would be wrong in many of them.
    let plain = cases
        .iter()
        .filter(|[x, y, z]| x * y + z != x.mul_add(*y, *z));
    assert!(plain.count() > cases.len() / 4);
    for ran in common::run_everywhere("fused", FUSED, &(lines.join("\n") + "\n")) {
        assert_eq!((ran.err.as_str(), ran.code), ("", 0));
        assert_eq!(ran.out.lines().collect::<Vec<_>>(), answers);
    }
}

// ---- the angle of a point and how far it is: `atan2` and `hypot` ----------------------

const ANGLES_CHECK: &str = include_str!("math/angles.gft");
const ANGLES: &str = include_str!("math/angles.txt");

/// What `math/angles.gft` says of every function in each of the builds: its cases, how
/// far its worst result is from the answer, and how many results are not the answer.
fn angle_results(tag: &str, cases: &str) -> Vec<BTreeMap<String, [i64; 3]>> {
    let runs = common::run_everywhere(tag, ANGLES_CHECK, cases);
    assert!(!runs.is_empty());
    let of_line = |line: &str| {
        let mut parts = line.split(' ');
        let name = parts.next().expect("a name").to_string();
        let mut number = || parts.next().and_then(|p| p.parse().ok()).expect("a number");
        (name, [number(), number(), number()])
    };
    let of_run = |ran: &common::Ran| {
        assert_eq!((ran.err.as_str(), ran.code), ("", 0));
        ran.out.lines().map(of_line).collect()
    };
    runs.iter().map(of_run).collect()
}

#[test]
fn a_point_has_the_closest_angle_and_a_distance_at_every_size() {
    let cases = (ANGLES.lines().count() / 2) as i64;
    assert!(cases >= 1000);
    for results in angle_results("angles", ANGLES) {
        // The quotient of the sides is not rounded before its angle is taken, so the
        // angle is the closest number in all but one case of some thousands.
        let [count, worst, beside] = results["atan2"];
        assert_eq!((count, worst), (cases, beside.min(1)));
        assert!(beside * 500 <= cases, "{beside} of {cases} angles");
        // The distance is the root of the sum of the squares, as it is in Rust on
        // Windows: off by one in a tenth of the cases, and never by more, also where
        // the squares themselves would be no numbers.
        let [count, worst, _] = results["hypot"];
        assert_eq!((count, worst), (cases, 1));
    }
}
