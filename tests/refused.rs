//! What must be refused, or stop with an error: cases no other test holds.
mod common;

use common::{diag_codes, run_full};

fn main_of(body: &str) -> String {
    format!("fn main() uses io {{\n{body}\n}}\n")
}

#[test]
fn what_would_break_memory_or_types_is_refused() {
    let take = "fn take(s: string) -> i64 { return len(s); }\n";
    let cases = [
        // Set on one way through the round only, so another round may find it gone.
        ("E0605", format!("{take}{}", main_of("let mut s = \"a\" + \"b\"; for i in 0..3 { if i == 1 { s = \"d\" + \"e\"; } print(take(s)); }"))),
        ("E0404", main_of("let mut v = [\"a\" + \"b\"]; for x in &v { v[0] = \"c\" + \"d\"; print(x); }")),
        ("E0604", format!("struct P {{ name: string }}\n{}", main_of("let v = [P { name: \"a\" + \"b\" }]; let s = v[0].name; print(s); print(v);"))),
        ("E0704", main_of("let b = 1 > 2; match b { true => print(1), }")),
        ("E0706", main_of("match 3 { 9..=1 => print(1), _ => print(2), }")),
        ("E0802", format!("fn t() -> result<i64, string> {{ return err(\"x\"); }}\nfn n() -> result<i64, i64> {{ let x = t()?; return ok(x); }}\n{}", main_of("match n() { ok(x) => print(x), err(e) => print(e), }"))),
        ("E0303", format!("fn loud(n: &i64) -> i64 uses io {{ print(n); return n; }}\nfn apply(f: fn(&i64) -> i64) -> i64 {{ return f(1); }}\n{}", main_of("print(apply(loud));"))),
        ("E0301", format!("fn loud(n: i64) -> i64 uses io {{ print(n); return n; }}\nfn pure(n: i64) -> i64 {{ return n.loud(); }}\n{}", main_of("print(pure(1));"))),
        ("E0201", format!("fn a(x: i64) -> i64 {{ return x; }}\n{}", main_of("let f = a; print(f == a);"))),
    ];
    for (code, src) in cases {
        assert_eq!(diag_codes(&src), [code], "{src}");
    }
}

#[test]
fn every_function_that_takes_a_position_checks_it() {
    for (what, message) in [
        (
            "print(v.slice(3, 1));",
            "the slice from 3 to 1 ends before it starts",
        ),
        (
            "print(v.slice(1, 9));",
            "index 9 is out of range for length 5",
        ),
        ("v.swap(0, 5);", "index 5 is out of range for length 5"),
        ("v.swap(5, 0);", "index 5 is out of range for length 5"),
        (
            "print(v.remove(5));",
            "index 5 is out of range for length 5",
        ),
        (
            "print(v.swap_remove(5));",
            "index 5 is out of range for length 5",
        ),
        ("v.insert(6, 1);", "index 6 is out of range for length 5"),
    ] {
        let ran = run_full(&main_of(&format!(
            "let mut v: vec<i64> = [1, 2, 3, 4, 5]; {what}"
        )));
        assert_eq!(ran.code, 101, "{what}");
        assert!(
            ran.err.starts_with(&format!("error: {message}\n")),
            "{what}: {}",
            ran.err
        );
    }
}
