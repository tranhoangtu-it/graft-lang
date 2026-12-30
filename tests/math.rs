//! The functions of `f64` that have no exact answer, compared with answers of 60 digits
//! (see `math/answers.py`) and, for the special numbers and for powers, with those of Rust.

mod common;

use std::collections::BTreeMap;

const CHECK: &str = include_str!("math/check.gft");
const FUSED: &str = include_str!("math/fused.gft");
const ANSWERS: &str = include_str!("math/answers.txt");
const CLOSEST: &str = include_str!("math/closest.txt");
const NEAR_ANGLES: &str = include_str!("math/near_angles.txt");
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
fn angles_keep_their_digits_beside_a_right_angle_and_where_they_are_small() {
    no_result_is_further_off("near angles", NEAR_ANGLES, 4, 1);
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

// ---- sinh, cosh, tanh, their inverses, exp_m1 and ln_1p ---------------------------------

const HYPERBOLIC: &str = include_str!("math/hyperbolic.gft");
const HYPERBOLIC_ANSWERS: &str = include_str!("math/hyperbolic.txt");
/// Answers on both sides of every place where a function goes over to another formula, or
/// where a part of one no longer counts, with the number of the range each is from.
const HYPERBOLIC_RANGES: &str = include_str!("math/hyperbolic_ranges.txt");
/// What Rust gives on Windows and on Linux (see `math/rust_hyperbolic.rs`).
const HYPERBOLIC_RUST: [&str; 2] = [
    include_str!("math/rust_hyperbolic_windows.txt"),
    include_str!("math/rust_hyperbolic_linux.txt"),
];

/// Lines `name x answer`, the numbers as their bits, with a sign or without.
fn hyperbolic_lines(text: &str) -> Vec<(&str, i64, f64)> {
    let bits = |n: &str| n.parse::<i128>().map(|n| n as i64).ok();
    let number = |part: Option<&str>| part.and_then(bits).expect("bits");
    let line = |line| {
        let mut parts = str::split(line, ' ');
        let name = parts.next().expect("a name");
        let x = number(parts.next());
        (name, x, f64::from_bits(number(parts.next()) as u64))
    };
    text.lines().map(line).collect()
}

/// What Graft gives for the numbers of these lines. Every build on every system has to
/// give the same bits.
fn hyperbolic_results(tag: &str, cases: &str) -> Vec<f64> {
    let mut runs = common::run_everywhere(tag, HYPERBOLIC, cases).into_iter();
    let first = runs.next().expect("a run");
    assert_eq!((first.err.as_str(), first.code), ("", 0));
    for other in runs {
        assert_eq!(other.out, first.out);
    }
    let asked = hyperbolic_lines(cases);
    let got = hyperbolic_lines(&first.out);
    assert_eq!(got.len(), asked.len());
    let same = |(a, g): (&(&str, i64, f64), &(&str, i64, f64))| (a.0, a.1) == (g.0, g.1);
    assert!(asked.iter().zip(&got).all(same));
    got.into_iter().map(|(_, _, result)| result).collect()
}

/// How many numbers of its kind lie between two finite numbers.
fn hyperbolic_distance(name: &str, a: f64, b: f64) -> i64 {
    let place = |n: f64| match n.to_bits() as i64 {
        bits if bits < 0 => i64::MIN - bits,
        bits => bits,
    };
    // An `f32` is kept as the `f64` with the same value, whose last 29 bits are 0.
    let step = if name.ends_with("32") { 1 << 29 } else { 1 };
    (place(a) - place(b)).abs() / step
}

/// How many of the results for one function, and in one range if the lines tell them apart,
/// there are, and how many of them are not the closest number but the one beside it. No result
/// may be further off than that.
fn hyperbolic_counts<'a>(tag: &str, answers: &'a str) -> BTreeMap<(&'a str, &'a str), [usize; 2]> {
    let ranges = answers.lines().map(|line| line.split(' ').nth(3));
    let cases = hyperbolic_lines(answers);
    let mut counts: BTreeMap<_, [usize; 2]> = BTreeMap::new();
    for ((&(name, x, answer), result), range) in cases
        .iter()
        .zip(hyperbolic_results(tag, answers))
        .zip(ranges)
    {
        let x = f64::from_bits(x as u64);
        let [all, beside] = counts.entry((name, range.unwrap_or_default())).or_default();
        *all += 1;
        if result.to_bits() == answer.to_bits() {
            continue;
        }
        *beside += 1;
        // Beside an answer that is infinite or zero there is no number that will do.
        let is_number = answer.is_finite() && answer != 0.0 && result.is_finite();
        assert!(is_number, "{name}({x:e}) is {result:e}, not {answer:e}");
        let off = hyperbolic_distance(name, result, answer);
        assert!(
            off <= 1,
            "{name}({x:e}) is {result:e}, {off} from {answer:e}"
        );
    }
    counts
}

#[test]
fn hyperbolic_results_are_the_closest_number_or_the_one_beside_it() {
    let per_function = hyperbolic_counts("hyperbolic", HYPERBOLIC_ANSWERS);
    assert_eq!(per_function.len(), 16);
    for ((name, _), [count, beside]) in per_function {
        assert!(count >= 50, "{name} has {count} cases");
        // Nearly all are the closest number itself.
        assert!(beside * 100 <= count, "{name}: {beside} of {count}");
    }
}

#[test]
fn hyperbolic_functions_keep_their_digits_where_one_formula_ends_and_the_next_begins() {
    let per_range = hyperbolic_counts("hyperbolic-ranges", HYPERBOLIC_RANGES);
    assert_eq!(per_range.len(), 138);
    for ((name, range), [count, beside]) in per_range {
        assert_eq!(count, 32);
        // A wrong digit in a formula shows as many results beside the closest number long before
        // one of them is further off.
        assert!(beside <= 1, "{name}, range {range}: {beside} of {count}");
    }
}

#[test]
fn hyperbolic_functions_of_special_numbers_give_what_they_give_in_rust() {
    let got = hyperbolic_results("hyperbolic-special", HYPERBOLIC_RUST[0]);
    for (system, text) in ["Windows", "Linux"].iter().zip(HYPERBOLIC_RUST) {
        let cases = hyperbolic_lines(text);
        assert_eq!(cases.len(), got.len());
        assert!(cases.len() > 900);
        for (&(name, x, rust), &result) in cases.iter().zip(&got) {
            let x = f64::from_bits(x as u64);
            let said = format!("{name}({x:e}) is {result:e}, in Rust on {system} {rust:e}");
            if rust.is_nan() {
                assert!(result.is_nan(), "{said}");
            } else if rust == 0.0 || rust.is_infinite() {
                assert_eq!(result.to_bits(), rust.to_bits(), "{said}");
            } else if name == "atanh" && x == -0.9999999999999999 {
                // Rust works this one out as ln(1 + 2x / (1 - x)) / 2 and rounds `1 - x` to 2:
                // it gives -18.368 where the answer is -18.715, and 18.715 for `-x`.
                assert_eq!(result, -18.714973875118524, "{said}");
            } else {
                let is_number = result.is_finite() && result != 0.0;
                assert!(is_number, "{said}");
                assert!(hyperbolic_distance(name, result, rust) <= 1, "{said}");
            }
        }
    }
}

// ---- a product and a sum in one step ---------------------------------------------------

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
        .map(|[x, y, z]| x.mul_add(*y, *z).to_bits().to_string())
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

/// Products and sums at both ends of the range: a product or a sum that has not all its
/// digits there, one that is too large before the other is taken away, and one of the
/// two far below the last digit of the other.
fn fused_cases_at_the_ends() -> Vec<[f64; 3]> {
    let mut seed: u64 = 88172645463325252;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    // The bits of a number but for its exponent, with many zeros at the end in some.
    let digits = |bits: u64, how: u64| {
        let kept = [!0u64 << 30, !0 << 47, !0][how as usize % 3];
        let sign = bits & (1 << 63);
        sign | (bits & kept & ((1 << 52) - 1))
    };
    let exponent = |field: i64| (field.clamp(0, 2046) as u64) << 52;
    let mut cases = Vec::new();
    for i in 0..4000 {
        let [a, b, c, how] = [next(), next(), next(), next()];
        // Where the product lies.
        let middle = [-51, 1, 2046, (how >> 8) as i64 % 2047][i % 4] + (how >> 20) as i64 % 9 - 4;
        let x_field = (a >> 52) as i64 % 2047;
        let x = f64::from_bits(digits(a, how) | exponent(x_field));
        let y = f64::from_bits(digits(b, how) | exponent(middle - x_field + 1023));
        let near = exponent(middle + (c >> 53) as i64 % 120 - 60);
        let z = match (how >> 30) % 5 {
            0 => -(x * y),
            1 => f64::from_bits((-(x * y)).to_bits() ^ (c % 4)),
            2 => f64::from_bits((c % 64) | (c & (1 << 63))),
            3 => f64::from_bits(digits(c, how) | near),
            _ => f64::from_bits(digits(c, 2) | near),
        };
        if z.is_finite() {
            cases.push([x, y, z]);
        }
    }
    cases
}

#[test]
fn a_product_and_a_sum_are_rounded_once_at_the_ends_of_the_range() {
    let cases = fused_cases_at_the_ends();
    assert!(cases.len() > 3000);
    let bits = |n: f64| (n.to_bits() as i64).to_string();
    let lines: Vec<String> = cases.iter().map(|c| c.map(bits).join(" ")).collect();
    let answers: Vec<String> = cases
        .iter()
        .map(|[x, y, z]| x.mul_add(*y, *z).to_bits().to_string())
        .collect();
    for ran in common::run_everywhere("fused-ends", FUSED, &(lines.join("\n") + "\n")) {
        assert_eq!((ran.err.as_str(), ran.code), ("", 0));
        let got: Vec<&str> = ran.out.lines().collect();
        assert_eq!(got.len(), answers.len());
        for ((got, answer), case) in got.iter().zip(&answers).zip(&cases) {
            assert_eq!(got, answer, "{case:?}");
        }
    }
}

const SHORT_CHECK: &str = include_str!("math/short.gft");
const SHORT: &str = include_str!("math/short.txt");

#[test]
fn every_function_of_f32_gives_the_closest_number() {
    let name = |line: &'static str| line.split(' ').next().expect("a name");
    let functions: BTreeMap<&str, ()> = SHORT.lines().map(|l| (name(l), ())).collect();
    assert_eq!(functions.len(), 17);
    assert!(SHORT.lines().count() > 100 * 17);
    for ran in common::run_everywhere("short", SHORT_CHECK, SHORT) {
        // It prints the cases with another result.
        assert_eq!((ran.err.as_str(), ran.out.as_str(), ran.code), ("", "", 0));
    }
}
