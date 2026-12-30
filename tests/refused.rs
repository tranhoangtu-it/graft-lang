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

/// A type that is written where Graft has no room for it says what is read there, so the error
/// says where to write it instead.
#[test]
fn a_written_type_of_what_is_read_does_not_get_lost() {
    let cases = [
        "print(Vec::<u8>::from([\"300\".parse().unwrap_or(1)]));",
        "print(Box::<u8>::new(\"300\".parse().unwrap_or(1)));",
        "print(S::<u8> { v: \"300\".parse().unwrap_or(1) });",
    ];
    for body in cases {
        let src = format!("struct S<T> {{ v: T }}\n{}", main_of(body));
        assert_eq!(diag_codes(&src), ["E0002"], "{src}");
    }
}

/// A list whose part is lent is not used before that is over: its length and one of its
/// elements are not where they were.
#[test]
fn a_list_stays_alone_as_long_as_a_part_of_it_is_lent() {
    let bump = "fn bump(v: &mut [i64]) -> i64 { v[0] += 1; v[0] }\n";
    let cases = [
        (
            "E0404",
            "let row = &mut v[1..3]; print(v.len()); row[0] = 1;",
        ),
        ("E0404", "let row = &mut v[1..3]; v.push(1); row[0] = 1;"),
        (
            "E0404",
            "let row = &mut v[1..3]; if row[0] == 1 { row[0] = 2; print(v[0]); }",
        ),
        (
            "E0404",
            "let row = &mut v[1..3]; let x = &mut row[1]; row[0] = 1; print(v[0]); *x = 2;",
        ),
        (
            "E0404",
            "let row = &mut v[1..3]; for i in 0..2 { if row[i] == 9 { v.push(1); return; } }",
        ),
        (
            "E0404",
            "let f = || v.len(); let row = &mut v[1..3]; row[0] = f();",
        ),
        ("E0404", "v[0..2].fill(v[3]);"),
        ("E0404", "add(&mut v[0..2], v[3]);"),
        ("E0203", "v[1..][0] = 9;"),
        ("E0203", "let row = &mut v[1..][0..2][0]; *row = 1;"),
        ("E0403", "let mut row = &mut v[1..]; row[0] = 1;"),
        (
            "E0403",
            "let kept = some(&mut v[1..]); print(kept.is_some());",
        ),
        (
            "E0408",
            "thread::scope(|s| { let row = &mut v[1..3]; s.spawn(|| { row[0] = 5; }); });",
        ),
        (
            "E0408",
            "thread::scope(|s| { for c in v.chunks_mut(2) { s.spawn(|| { c[0] = 5; }); } });",
        ),
    ];
    let add = "fn add(v: &mut [i64], n: i64) { v[0] += n; }\n";
    for (code, body) in cases {
        let main = main_of(&format!("let mut v: vec<i64> = [1, 2, 3, 4]; {body}"));
        let found = diag_codes(&format!("{bump}{add}{main}"));
        assert_eq!(
            found.first().map(String::as_str),
            Some(code),
            "{body}: {found:?}"
        );
    }
    let beyond = run_full(&main_of(
        "let mut v: vec<i64> = [1, 2, 3, 4]; let row = &mut v[2..5]; row[0] = 1;",
    ));
    assert_eq!(beyond.code, 101);
    assert!(beyond
        .err
        .starts_with("error: index 5 is out of range for length 4\n"));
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

/// `x += f(&mut x)` works its value out first, as Rust does for numbers. Written out as
/// `x = x + f(&mut x)` Rust reads `x` before the call, which would be another number: that
/// form says so instead of giving one of the two.
#[test]
fn a_value_is_not_read_before_the_rest_of_it_changes_it() {
    let bump = "fn bump(x: &mut i64) -> i64 { *x += 10; 1 }\n";
    let explicit = main_of("let mut x = 1; x = x + bump(&mut x); print(x);");
    let found = diag_codes(&format!("{bump}{explicit}"));
    assert_eq!(
        found.first().map(String::as_str),
        Some("E0404"),
        "{found:?}"
    );
    let compound = main_of("let mut x = 1; x += bump(&mut x); print(x);");
    assert_eq!(run_full(&format!("{bump}{compound}")).out, "12\n");
}

/// Something with a function `drop` has one owner for good: what would copy it is refused where
/// it stands, and so is a lambda that would let it go at another time than Rust does.
#[test]
fn nothing_copies_or_hides_what_has_a_function_drop() {
    let own = "struct Own { id: i64 }\nfn Own::drop(self: &mut Own) uses io { print(self.id); }\nfn show(o: &Own) uses io { print(o.id); }\n";
    let cases = [
        (
            "E0201",
            "let (w, x) = v.partition(|o| o.id == 1); print(w.len(), x.len());",
            "`partition` makes a copy of a `Own`",
        ),
        (
            "E0201",
            "print(v.min_by(|a, b| a.id < b.id).id);",
            "as in `list[0].name`",
        ),
        (
            "E0201",
            "let w = v[1..]; print(w.len());",
            "a part of a list is a copy",
        ),
        (
            "E0408",
            "let o = Own { id: 3 }; let p = Own { id: 4 }; let f = move || show(&o); f(); show(&p);",
            "leave out `move`",
        ),
        (
            "E0408",
            "let o = Own { id: 3 }; thread::spawn(move || print(o.id)).join().unwrap();",
            "the thread uses only `o.id`",
        ),
    ];
    for (code, body, says) in cases {
        let src = format!(
            "{own}{}",
            main_of(&format!(
                "let v = [Own {{ id: 1 }}, Own {{ id: 2 }}]; {body}"
            ))
        );
        let project = common::project_from(&src).unwrap_or_else(|d| panic!("{}", d.to_human()));
        let found = graft::check::check_project(&project);
        let first = found.first().expect("it is refused");
        assert_eq!(first.code, code, "{body}: {}", first.message);
        assert!(first.message.contains(says), "{body}: {}", first.message);
    }
}

/// A list hands out copies of its elements where Rust lends them, and copies them part by
/// part where Rust calls `clone`. Nobody can tell as long as a `clone` only copies, so one
/// that does anything else is refused instead of running at other times than in Rust.
#[test]
fn a_clone_written_by_hand_only_copies() {
    let refused = [
        "struct T { id: u32, copies: u32 }\nimpl Clone for T { fn clone(&self) -> Self { T { id: self.id, copies: self.copies + 1 } } }",
        "struct T { a: u32, b: u32 }\nimpl Clone for T { fn clone(&self) -> Self { T { a: self.b, b: self.a } } }",
        "struct T(u32, String);\nimpl Clone for T { fn clone(&self) -> Self { T(self.0, String::new()) } }",
        "enum T { A(u32), B }\nimpl Clone for T { fn clone(&self) -> Self { match self { T::A(n) => T::A(*n), T::B => T::A(0) } } }",
        "struct T { id: u32 }\nfn note(id: u32) -> u32 { id }\nimpl Clone for T { fn clone(&self) -> Self { T { id: note(self.id) } } }",
    ];
    for src in refused {
        assert_eq!(
            diag_codes(&format!("{src}\nfn main() {{}}\n")),
            ["E0516"],
            "{src}"
        );
    }
    let plain = [
        "struct T { id: u32, name: String }\nimpl Clone for T { fn clone(&self) -> Self { T { id: self.id, name: self.name.clone() } } }",
        "struct T(u32, String);\nimpl Clone for T { fn clone(&self) -> Self { T(self.0, self.1.clone()) } }",
        "struct T { cells: Vec<u8>, name: String }\nimpl Clone for T { fn clone(&self) -> Self { Self { cells: self.cells.to_vec(), name: self.name.to_string() } } }",
        "enum T { A(String), B { n: u32 }, C }\nimpl Clone for T { fn clone(&self) -> Self { match self { T::A(s) => T::A(s.clone()), T::B { n } => T::B { n: *n }, T::C => T::C } } }",
    ];
    for src in plain {
        let found = diag_codes(&format!("{src}\nfn main() {{}}\n"));
        assert!(found.is_empty(), "{src}: {found:?}");
    }
}

/// `clamp` with its bounds the wrong way round stops, as it does in Rust.
#[test]
fn clamp_takes_the_lower_bound_first() {
    let crossed = run_full(&main_of("let low = 3; print(clamp(5, low, 1));"));
    assert_eq!(crossed.code, 101);
    assert!(
        crossed
            .err
            .starts_with("error: `clamp` takes the lower bound first"),
        "{}",
        crossed.err
    );
    assert_eq!(run_full(&main_of("print(clamp(5, 1, 3));")).out, "3\n");
}
