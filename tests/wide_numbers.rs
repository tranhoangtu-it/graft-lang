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
