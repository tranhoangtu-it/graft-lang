//! `u128` and `i128`: all their operations, compared with what Rust itself makes of them.

mod common;

#[path = "wide/operations.rs"]
#[allow(clippy::all)]
#[rustfmt::skip]
mod operations;

/// Runs the program and says the first line that is not as in `want`.
fn first_difference(source: &str, want: &str, release: bool) -> Option<String> {
    let ran = common::run_tier(source, release);
    assert_eq!((ran.err.as_str(), ran.code), ("", 0));
    let mut lines = ran.out.lines().zip(want.lines());
    let differs = lines.find(|(got, want)| got != want);
    if let Some((got, want)) = differs {
        let mut parts = got.split(' ').zip(want.split(' '));
        let first = parts.position(|(g, w)| g != w);
        return Some(format!(
            "part {first:?} of\n{got}\nwhich is in Rust\n{want}"
        ));
    }
    (ran.out.len() != want.len()).then(|| "one of them says more".to_string())
}

#[test]
fn all_operations_give_what_they_give_in_rust() {
    let source = include_str!("wide/operations.rs");
    let source = format!("{source}\nfn main() {{ print!(\"{{}}\", report()); }}\n");
    let want = operations::report();
    for release in [false, true] {
        if let Some(why) = first_difference(&source, &want, release) {
            panic!("release: {release}, {why}");
        }
    }
}

#[test]
fn a_division_by_zero_says_where() {
    for ty in ["u128", "i128", "u64"] {
        for op in ["/", "%"] {
            let source = format!(
                "fn half(a: {ty}, b: {ty}) -> {ty} {{\n    a {op} b\n}}\nfn main() {{\n    let mut zero: {ty} = 1;\n    zero -= 1;\n    print(half(7, zero));\n}}\n"
            );
            for release in [false, true] {
                let ran = common::run_tier(&source, release);
                let want = "error: division by zero\n  at test.gft:2 in half\n";
                assert_eq!((ran.err.as_str(), ran.code), (want, 101), "{ty} {op}");
            }
        }
    }
}

#[test]
fn numbers_of_other_types_do_not_go_together() {
    let codes = |body: &str| common::diag_codes(&format!("fn main() {{ {body} }}"));
    // What is an `i64` because of its type and not because nobody said otherwise.
    for body in [
        "let x: u128 = 1; let y: i64 = 2; print(x + y);",
        "let x: u128 = 1; let y: u64 = 2; print(x == y);",
        "let x: u128 = 1; let y: i128 = 2; print(x * y);",
        "let x: u128 = 1; let y: i64 = x; print(y);",
        "let x: u128 = [1, 2].len(); print(x);",
        "let x: i128 = 5; let list = [1, 2]; print(list[x]);",
        "let x: u128 = 5; print(big(1) + x);",
    ] {
        assert_eq!(codes(body), ["E0201"], "{body}");
    }
    for body in [
        "let x: i128 = 340282366920938463463374607431768211455; print(x);",
        "let x: i64 = 340282366920938463463374607431768211455; print(x);",
        "let x = 340282366920938463463374607431768211456u128; print(x);",
        "let x: u128 = 5; match x { 340282366920938463463374607431768211455 => print(1), _ => {} } let y: i64 = 7; match y { 99999999999999999999 => print(1), _ => {} }",
    ] {
        assert_eq!(codes(body), ["E0003"], "{body}");
    }
}

/// `let mut sum = 0;` is what is added to it later.
#[test]
fn a_literal_without_a_type_becomes_what_it_meets() {
    for (body, want) in [
        (
            "let mut sum = 0; let x: u128 = 1 << 70; sum += x; print(sum);",
            "1180591620717411303424\n",
        ),
        (
            "let mut list = [0; 3]; let x: i128 = 1 << 70; list[1] += x; print(list);",
            "[0, 1180591620717411303424, 0]\n",
        ),
        (
            "let mut f: u128 = 1; for i in 1..=30 { f *= i; } print(f);",
            "265252859812191058636308480000000\n",
        ),
    ] {
        for release in [false, true] {
            let ran = common::run_tier(&format!("fn main() {{ {body} }}"), release);
            assert_eq!((ran.out.as_str(), ran.code), (want, 0), "{body}");
        }
    }
    // A range has no room for one of 128 bits, which is said by a fix that is sure.
    let source = "fn main() { let f: u128 = (1..=30).product(); print(f); }";
    let project = common::project_from(source).expect("it parses");
    let found = graft::check::check_project(&project);
    let is_sure = |d: &graft::diag::Diagnostic| d.fix.as_ref().is_some_and(|f| f.sure);
    assert!(!found.is_empty() && found.iter().all(is_sure));
}
