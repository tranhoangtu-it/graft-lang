//! What must be refused, or stop with an error: cases no other test holds.
mod common;

use common::{compile, diag_codes, run_full};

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
        // An end goes with how many numbers there are.
        ("E0203", main_of("let mut r = 1..5; r.end = 9; print(r);")),
        // There is no end to them, or it is not known yet.
        ("E0207", main_of("print(\"{:?}\", 2..);")),
        ("E0801", main_of("let mut it; it = 10..; print(it.next());")),
        ("E0801", main_of("let c = args().is_empty(); let r = if c { 1.. } else { 5.. }; for i in r { print(i); break; }")),
        ("E0407", main_of("let mut m: map<i64, i64> = new_map(); for entry in m.iter_mut() { entry.1 += 1; }")),
        // The value has one owner, which is the name for all of it or the one for a part.
        ("E0707", main_of("let s = some(\"a\" + \"b\"); match s { all @ some(t) => print(\"{all:?}{t}\"), none => {} }")),
        ("E0403", main_of("let mut v = [1, 2, 3]; if let [first, rest @ ..] = &mut v { *first = 1; rest[0] = 2; } print(v);")),
    ];
    for (code, src) in cases {
        assert_eq!(diag_codes(&src), [code], "{src}");
    }
}

/// Patterns of Rust that do not fit what they are for are refused by both.
#[test]
fn patterns_that_do_not_fit_are_refused() {
    let known = "#[derive(Clone, Copy)] struct P { x: i32, y: i32 }\nenum E { A(i32, i32), B(i32) }\nimpl P { const MOST: i32 = 5; }\n";
    let cases = [
        (
            "E0002",
            "let (a, .., b, ..) = (1, 2, 3, 4); println!(\"{a}{b}\");",
        ),
        (
            "E0706",
            "let (a, b, c, ..) = (1, 2); println!(\"{a}{b}{c}\");",
        ),
        (
            "E0703",
            "match E::B(1) { E::A(a, b, c, ..) => println!(\"{a}{b}{c}\"), E::B(_) => {} }",
        ),
        (
            "E0704",
            "let o = Some(3); let Some(x) = o; println!(\"{x}\");",
        ),
        (
            "E0704",
            "let v = 5; let (P::MOST, x) = (v, 1); println!(\"{x}\");",
        ),
        ("E0103", "let (a, .., a) = (1, 2, 3); println!(\"{a}\");"),
        (
            "E0101",
            "match E::B(1) { E::A(x, _) | E::B(y) => println!(\"{x}\") }",
        ),
        (
            "E0512",
            "let f = |P { z, .. }: P| z; println!(\"{}\", f(P { x: 1, y: 2 }));",
        ),
    ];
    for (code, body) in cases {
        let src = format!("{known}fn main() {{ {body} }}\n");
        assert_eq!(diag_codes(&src), [code], "{src}");
    }
    // Two arms for each of seven values are more than anybody would write.
    let all: Vec<String> = (0..7)
        .map(|i| format!("(Ok(n{i}) | Err(n{i}), _)"))
        .collect();
    let src = format!(
        "fn f(v: [(Result<i32, i32>, u8); 7]) -> i32 {{ let [{}] = v; n0 }}\nfn main() {{}}\n",
        all.join(", ")
    );
    assert_eq!(diag_codes(&src), ["E0707"], "{src}");
    // What the function prints would come too early, and its braces do not hide that.
    let src = format!("{known}fn say(P {{ x, .. }}: P, [_]: [i32; 1]) -> i32 {{ println!(\"say {{x}}\"); x }}\nfn main() {{ let v = [P {{ x: 1, y: 2 }}]; let mut it = v.iter().map(|&p| say(p, [1])); println!(\"made\"); println!(\"{{:?}}\", it.next()); }}\n");
    assert_eq!(diag_codes(&src), ["E0408"], "{src}");
}

/// A number as it is written has to fit into the type that somebody declared for it, as in Rust.
#[test]
fn a_number_without_room_in_its_declared_type_is_refused() {
    let refused = [
        "let x = 300i8;",
        "let x = 128i8;",
        "let x = 0x1_0000u16;",
        "let x = 4294967296u32;",
        "let x: u8 = 256;",
        "let x: u8 = -1;",
        "let x: i8 = 0x80;",
        "let x: i32 = -2147483649;",
        "let x: usize = -1;",
        "let x: vec<vec<u8>> = [[1], [2, 300]];",
        "let x: [u16; 9] = [65536; 9];",
        "let x: (u8, option<i8>) = (1, some(128));",
        "let x: u8 = if c { 1 } else { match c { true => 2, _ => 1000 } };",
        "let x = small(256);",
        "let x = short(&[1, 40000]);",
        "let x = P { a: 1, b: -129 };",
        "let x = E::A(70000);",
    ];
    let known = "struct P { a: u8, b: i8 }\nenum E { A(u16) }\nfn small(n: u8) -> u8 { n }\nfn short(v: &[i16]) -> i64 { len(v) }\n";
    let source = |body: &str| format!("{known}fn main() {{ let c = len(\"a\") > 0; {body} }}\n");
    for body in refused {
        assert_eq!(diag_codes(&source(body)), ["E0003"], "{body}");
    }
    assert_eq!(diag_codes("const K: u8 = 256;"), ["E0003"]);
    for ret in ["256", "return 256;"] {
        let of_function = format!("fn f() -> u8 {{ {ret} }}\n");
        assert_eq!(diag_codes(&of_function), ["E0003"], "{ret}");
    }
    let fine = [
        "let x = -128i8;",
        "let x = 4294967295u32;",
        "let x: i8 = -128;",
        "let x: u64 = 18446744073709551615;",
        "let x: u8 = 300 as u8;",
        "let x: i32 = 0x7fff_ffff;",
        // Only its use says that this is a `u8`, which nobody declared.
        "let mut x = 0; x += small(1); if x < 256 { x += 300; }",
    ];
    for body in fine {
        assert!(diag_codes(&source(body)).is_empty(), "{body}");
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

/// `list.first()` and the like give a copy of the element, which owns what is shared as well: how
/// many owners there are cannot be asked about that, neither here nor in a function.
#[test]
fn the_owners_of_a_copy_are_not_counted() {
    let count = "fn count(a: &arc<string>) -> i64 { arc::strong_count(a) as i64 }\n";
    let list = "let a = arc::new(\"a\".to_string()); let v = [clone(&a)]; ";
    for body in [
        "print(arc::strong_count(v.first().unwrap()));",
        "if let some(x) = v.last() { print(count(x)); }",
        "let x = v.get(0).unwrap(); print(count(x));",
        "for x in v.rev() { print(arc::strong_count(x)); }",
        "print(v.rev().map(|x| count(x)).sum());",
        "let c = &v[..1]; print(count(&c[0]));",
    ] {
        let found = diag_codes(&format!("{count}{}", main_of(&format!("{list}{body}"))));
        assert_eq!(found, ["E0408"], "{body}");
    }
    for body in [
        "print(arc::strong_count(&v[0]));",
        "for x in &v { print(count(x)); }",
        "let x = &v[0]; let y = &x; print(count(y));",
        "let x = clone(v.first()).unwrap(); print(count(&x));",
        "let mut r = &v[..]; while !r.is_empty() { print(count(&r[0])); r = &r[1..]; }",
    ] {
        let found = diag_codes(&format!("{count}{}", main_of(&format!("{list}{body}"))));
        assert!(found.is_empty(), "{body}: {found:?}");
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
            "print(v.windows(2).len());",
            "`windows` makes a copy of a `Own`",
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

/// A `clone` written by hand that does more than to copy runs where the program says so. What
/// Graft would copy on its own, where Rust lends a value, is refused then instead of running it.
#[test]
fn a_clone_written_by_hand_runs_nowhere_on_its_own() {
    let counted = "struct T { id: u32, copies: u32 }\nimpl Clone for T { fn clone(&self) -> Self { T { id: self.id, copies: self.copies + 1 } } }\nfn new(id: u32) -> T { T { id, copies: 0 } }\n";
    let refused = [
        "struct H<'a> { t: &'a T }\nfn main() { let t = new(1); let h = H { t: &t }; println!(\"{} {}\", h.t.id, t.id); }",
        "fn main() { let v = vec![new(1), new(2)]; for w in v.windows(2) { println!(\"{}\", w[0].id); } }",
        "fn main() { let t = new(1); let u = clone(&t); println!(\"{} {}\", t.copies, u.copies); }",
        "fn main() { let (a, b) = (new(1), new(2)); let all = vec![&a, &b, &a]; println!(\"{} {}\", all.len(), a.id); }",
    ];
    for src in refused {
        let codes = diag_codes(&format!("{counted}{src}\n"));
        let is_told = |c: &String| matches!(c.as_str(), "E0201" | "E0403" | "E0604");
        assert!(codes.iter().any(is_told), "{src}: {codes:?}");
    }
    let fine = [
        "fn main() { let v = vec![new(1), new(2)]; let w = v.clone(); println!(\"{} {}\", w[0].copies, v[0].copies); }",
        "fn main() { let v = vec![new(1), new(2)]; for t in &v { println!(\"{}\", t.id); } let f = &v[1]; println!(\"{}\", f.copies); }",
    ];
    for src in fine {
        let found = diag_codes(&format!("{counted}{src}\n"));
        assert!(found.is_empty(), "{src}: {found:?}");
    }
    // One that only copies is no more than the derived one, and may run at any time.
    let plain = [
        "struct T { id: u32, name: String }\nimpl Clone for T { fn clone(&self) -> Self { T { id: self.id, name: self.name.clone() } } }",
        "struct T(u32, String);\nimpl Clone for T { fn clone(&self) -> Self { T(self.0, self.1.clone()) } }",
        "struct T { cells: Vec<u8>, name: String }\nimpl Clone for T { fn clone(&self) -> Self { Self { cells: self.cells.to_vec(), name: self.name.to_string() } } }",
        "enum T { A(String), B { n: u32 }, C }\nimpl Clone for T { fn clone(&self) -> Self { match self { T::A(s) => T::A(s.clone()), T::B { n } => T::B { n: *n }, T::C => T::C } } }",
    ];
    for src in plain {
        let kept = "struct H { t: T }\nfn main() { let v: Vec<T> = vec![]; let n = v.len(); if let Some(t) = v.first() { let h = H { t: t.clone() }; let _ = h; } println!(\"{n}\"); }";
        let found = diag_codes(&format!("{src}\n{kept}\n"));
        assert!(found.is_empty(), "{src}: {found:?}");
    }
}
/// `clamp` with its bounds the wrong way round stops, as it does in Rust.
#[test]
fn an_entry_of_a_map_is_not_changed_by_its_position() {
    let given = "use std::collections::BTreeMap;\nfn given() -> BTreeMap<usize, (usize, usize)> { BTreeMap::new() }\n";
    for step in [
        "for (k, v) in m.iter_mut().skip(1) { println!(\"{} {:?}\", k, v); }",
        "for (_, v) in m.iter_mut().rev() { v.0 += 1; }",
        "for (i, (_, v)) in m.iter_mut().enumerate().filter(|(i, _)| i % 2 == 0) { v.0 += i; }",
        "for ((_, v), x) in m.iter_mut().zip([7, 8]) { v.0 += x; }",
        "for e in m.iter_mut().take(1) { e.1.0 += 1; }",
        "m.iter_mut().filter(|(k, _)| **k > 1).for_each(|(_, v)| v.0 += 1);",
        "if let Some((_, v)) = m.iter_mut().nth(1) { v.0 += 1; }",
        "if let Some((_, v)) = m.iter_mut().next() { v.0 += 1; }",
        "if let Some((_, v)) = m.iter_mut().find(|(k, _)| **k > 1) { v.0 += 1; }",
        "if let Some((_, v)) = m.iter_mut().max_by_key(|(_, v)| v.0) { v.0 += 1; }",
    ] {
        let src = format!("{given}fn main() {{ let mut m = given(); {step} }}\n");
        let codes = diag_codes(&src);
        assert!(codes.iter().any(|c| c == "E0407"), "{codes:?} {src}");
    }
}

/// Rust writes `2..9` or `Iter([..])` for what is still to come, which is a list here.
#[test]
fn an_iterator_that_gave_some_values_is_not_shown_as_a_list() {
    for steps in [
        "let mut r = 1..9; r.next(); println!(\"{:?}\", r);",
        "let mut r = 1..=9; r.next(); println!(\"{r:?}\");",
        "let v = vec![1, 2]; let mut it = v.iter(); it.next(); let s = format!(\"{:?}\", it); println!(\"{s}\");",
        "let mut it = \"ab\".chars(); it.next(); dbg!(&it);",
        "let mut r = 1..9; r.next(); println!(\"{:?}\", Some(r.clone()));",
        "let mut r = 1..9; r.next(); println!(\"{:?}\", (1, r));",
        "let mut r = 1..9; r.next(); let t = r.clone(); println!(\"{:?}\", t);",
        "let mut r = 1..9; r.find(|x| x % 2 == 0); println!(\"{:?}\", r);",
    ] {
        assert_eq!(diag_codes(&main_of(steps)), ["E0002"], "{steps}");
    }
    // Another variable of the same name, and what was collected.
    for steps in [
        "let mut r = 1..9; r.next(); let r = vec![1]; println!(\"{:?}\", r);",
        "let mut r = 1..9; r.next(); println!(\"{:?}\", r.clone().collect::<Vec<_>>());",
    ] {
        assert_eq!(diag_codes(&main_of(steps)), [""; 0], "{steps}");
    }
}

/// What is not taken from the end of an iterator is still there afterwards.
#[test]
fn an_iterator_that_goes_on_is_not_turned_around() {
    for steps in [
        "let mut r = 0..10; let a: Vec<i32> = r.by_ref().rev().take(3).collect(); println!(\"{a:?} {:?}\", r.next());",
        "let mut r = 0..10; let a: Vec<i32> = (&mut r).rev().take(3).collect(); println!(\"{a:?} {:?}\", r.next());",
    ] {
        assert_eq!(diag_codes(&main_of(steps)), ["E0002"], "{steps}");
    }
}

/// `lines` reads all there is, so nothing can go on after it.
#[test]
fn lines_of_what_goes_on_are_not_read_at_once() {
    let src = "use std::io::{BufRead, Cursor, Read};\nfn main() { let mut c = Cursor::new(\"a\\nb\"); let v: Vec<_> = c.by_ref().lines().take(1).collect(); println!(\"{}\", v.len()); }\n";
    assert_eq!(diag_codes(src), ["E0002"]);
}

/// What remembers where it is lies in the variables of its function.
#[test]
fn a_lambda_does_not_ask_an_iterator_without_an_end() {
    for steps in [
        "let mut it = 1..; let mut f = || it.next().unwrap(); println!(\"{} {}\", f(), f());",
        "let mut it = 1..; let v: Vec<(char, i32)> = \"abc\".chars().map(|c| (c, it.next().unwrap())).collect(); println!(\"{v:?}\");",
        "let mut ids = 0..u32::MAX; let mut f = move || ids.next(); println!(\"{:?}\", f());",
    ] {
        let codes = diag_codes(&main_of(steps));
        assert!(codes.iter().any(|c| c == "E0801"), "{codes:?} {steps}");
    }
}

/// An array is a list here, so its length has to be said by the type of the map.
#[test]
fn a_new_array_in_a_map_of_an_unknown_type_is_refused() {
    let given = "use std::collections::HashMap;\nfn fill(m: &mut HashMap<u8, [i32; 2]>) { m.insert(1, [1, 2]); }\n";
    let of = |step: &str| {
        let src =
            format!("{given}fn main() {{ let mut m = HashMap::new(); fill(&mut m); {step} }}\n");
        diag_codes(&src)
    };
    assert_eq!(of("m.entry(2).or_default()[0] = 5;"), ["E0005"]);
    assert_eq!(
        of("println!(\"{:?}\", m.entry(2).or_default());"),
        ["E0005"]
    );
    assert_eq!(of("m.entry(2).or_insert([0; 2])[0] = 5;"), [""; 0]);
}

/// The key is worked out for every element that is looked for.
#[test]
fn a_key_that_changes_something_needs_a_name() {
    let step = "let mut keys = vec![1, 1]; let mut m: BTreeMap<i32, Vec<i32>> = BTreeMap::new(); for x in m.entry(keys.pop().unwrap()).or_default().iter_mut().rev() { *x += 1; }";
    assert_eq!(diag_codes(&main_of(step)), ["E0002"]);
}

#[test]
fn a_part_of_a_list_is_not_said_by_a_range_that_was_kept() {
    for steps in [
        "let v = vec![1, 2, 3]; let r = 0..2; println!(\"{:?}\", &v[r]);",
        "let v = vec![1, 2, 3]; let r = 0..=1; println!(\"{:?}\", &v[r]);",
    ] {
        assert_eq!(diag_codes(&main_of(steps)), ["E0201"], "{steps}");
    }
    // Nor is what stays as it is changed in a loop.
    let steps =
        "let mut s: BTreeSet<i64> = new_btree_set(); s.insert(1); for x in &mut s { x += 1; }";
    assert!(
        diag_codes(&main_of(steps)).contains(&"E0407".to_string()),
        "{steps}"
    );
}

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

/// A base that no digits are for stops the program, also when it is only known then.
#[test]
fn digits_are_for_a_base_up_to_36() {
    for call in [
        "'1'.to_digit(37)",
        "'1'.to_digit(1)",
        "'x'.to_digit(0)",
        "char::from_digit(1, 37)",
    ] {
        let ran = run_full(&main_of(&format!("print({call}.is_some());")));
        assert_eq!((ran.out.as_str(), ran.code), ("", 101), "{call}");
        assert!(ran.err.starts_with("error: a base is "), "{}", ran.err);
    }
}

/// A range in a pattern lies between two numbers that are written there, and the error says what to
/// write for one that has no end or is named by the program.
#[test]
fn a_range_in_a_pattern_has_two_written_ends() {
    for (pattern, says) in [
        ("100.. =>", "as in `100..=u8::MAX`"),
        ("LOW..=20 =>", "`n if n >= LOW && n <= HIGH`"),
        ("10..=HIGH =>", "`n if n >= LOW && n <= HIGH`"),
    ] {
        let src = format!(
            "const LOW: u8 = 10; const HIGH: u8 = 20;\nfn main() {{ let n = 7u8; match n {{ {pattern} println!(\"in\"), _ => println!(\"out\") }} }}\n"
        );
        let Err(found) = common::project_from_rust(&src) else {
            panic!("{pattern} is read");
        };
        assert!(
            found[0].message.contains(says),
            "{pattern}: {}",
            found[0].message
        );
    }
}

/// What is read for an `impl Into<i128>` is an `i32` in Rust. It is made one of 128 bits by a call
/// that says so, and never read as one.
#[test]
fn what_is_read_is_not_turned_into_128_bits_unsaid() {
    let wide = "fn wide(x: impl Into<i128>) -> i128 { x.into() }";
    let read = |with: &str| {
        format!("{wide}\nfn main() {{ let n = \"3000000000\".parse().unwrap_or(3); println!(\"{{}}\", wide({with})); }}\n")
    };
    assert_eq!(diag_codes(&read("n")), ["E0201"]);
    assert_eq!(run_full(&read("i128::from(n)")).out, "3\n");
    assert_eq!(run_full(&read("7")).out, "7\n");
}

/// Days and seconds are added to a date by numbers that can be negative, also those that are read.
#[test]
fn what_is_added_to_a_date_can_be_read() {
    let src = main_of(
        "let day = DateTime::new(2026, 12, 30, 12, 0, 0).unwrap();
        let back = \"-5\".parse().unwrap_or(0);
        print(day.add_days(back));
        print(day.add_days(\"-1\".parse().unwrap_or(0)));
        print(day.add_seconds(\"-60\".parse().unwrap_or(0)));",
    );
    let days = "2026-12-25T12:00:00Z\n2026-12-29T12:00:00Z\n2026-12-30T11:59:00Z\n";
    assert_eq!(run_full(&src).out, days);
}

/// What the text of any error makes of a width is known where the error was made, and a copy of
/// what an entry lends cannot be changed in its place.
#[test]
fn what_would_get_lost_without_a_word_is_refused() {
    let cases = [
        "use std::error::Error;\nfn main() { let e: Box<dyn Error> = \"a\".into(); println!(\"{:>9}\", e); }\n",
        "use std::collections::BTreeMap;\nfn main() { let mut m = BTreeMap::from([(1, (3, 4))]); if let Some(mut e) = m.first_entry() { let (ref mut p, _) = *e.get_mut(); *p += 1; } }\n",
        "use std::fmt;\nstruct S;\nimpl fmt::Debug for S {}\nfn main() {}\n",
    ];
    for (src, code) in cases.iter().zip(["E0212", "E0002", "E0002"]) {
        assert_eq!(diag_codes(src), [code], "{src}");
    }
}

/// Where a type has a function of one name for each of two traits, a call has to say which one is
/// meant, and one of the type itself does not take the place of what `derive` makes.
#[test]
fn functions_of_the_same_name_are_told_apart_or_refused() {
    let refused = [
        (
            "E0102",
            "trait A { fn f(&self) -> i64; }\ntrait B { fn f(&self) -> i64; }\nstruct S;\nimpl A for S { fn f(&self) -> i64 { 1 } }\nimpl B for S { fn f(&self) -> i64 { 2 } }\nfn main() { println!(\"{}\", S.f()); }\n",
            "say which one is meant, as in `A::f(..)`",
        ),
        (
            "E0009",
            "#[derive(PartialEq, PartialOrd)]\nstruct Card { rank: u8 }\nimpl Card { fn cmp(&self, o: &Card) -> bool { self.rank > o.rank } }\nfn main() { println!(\"{}\", Card { rank: 1 }.cmp(&Card { rank: 2 })); }\n",
            "give it another name",
        ),
        (
            "E0102",
            "use std::fmt;\nstruct C;\nfn mark(f: &mut fmt::Formatter<'_>) -> fmt::Result { if f.alternate() { write!(f, \"#\")?; } write!(f, \"x\") }\nimpl fmt::Display for C { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { mark(f) } }\nfn main() { println!(\"{:#}\", C); }\n",
            "is known in the function `fmt` alone",
        ),
    ];
    for (code, src, says) in refused {
        let found = match common::project_from(src) {
            Ok(project) => graft::check::check_project(&project),
            Err(error) => vec![*error],
        };
        let first = found.first().expect("it is refused");
        assert_eq!(first.code, code, "{}", first.message);
        assert!(first.message.contains(says), "{}", first.message);
    }
}

/// Rust has several of these where there is one way here. The error says what to write.
#[test]
fn traits_of_the_library_that_are_not_there_say_what_to_write() {
    let hasher = "use std::collections::*;\nuse std::hash::*;\n#[derive(Default)]\nstruct Sum(u64);\nimpl Hasher for Sum { fn finish(&self) -> u64 { self.0 } fn write(&mut self, bytes: &[u8]) { for b in bytes { self.0 += *b as u64; } } }\n";
    let email = "use std::ops::Deref;\nstruct Email(String);\nimpl Deref for Email { type Target = String; fn deref(&self) -> &String { &self.0 } }\n";
    let cases = [
        (
            "E0005",
            "leave the last type out",
            format!("{hasher}fn main() {{ let mut m: HashMap<i32, i32, BuildHasherDefault<Sum>> = HashMap::default(); m.insert(1, 2); println!(\"{{:?}}\", m); }}\n"),
        ),
        (
            "E0005",
            "write it for the type of the hasher",
            format!("{hasher}fn tell<H: Hasher>(h: &mut H) {{ h.write_u8(1); }}\nfn main() {{ let mut s = Sum(0); tell(&mut s); }}\n"),
        ),
        (
            "E0005",
            "`write_u64` and a `write_usize`",
            "use std::hash::Hasher;\nstruct H(u64);\nimpl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { self.0 += b.len() as u64; } fn write_u64(&mut self, n: u64) { self.0 ^= n; } }\nfn main() {}\n".to_string(),
        ),
        // Whether the variable of a loop is a borrow is not said here.
        (
            "E0201",
            "is not plain here",
            format!("{email}fn main() {{ for e in &[Email(\"a\".into())] {{ let e: &Email = e; println!(\"{{}}\", e.len()); }} for e in [Email(\"a\".into())] {{ println!(\"{{}}\", *e); }} }}\n"),
        ),
        (
            "E0103",
            "one `impl` is enough for both",
            "use std::iter::Sum;\nstruct M(i64);\nimpl Sum for M { fn sum<I: Iterator<Item = M>>(i: I) -> M { M(i.map(|m| m.0).sum()) } }\nimpl<'a> Sum<&'a M> for M { fn sum<I: Iterator<Item = &'a M>>(i: I) -> M { M(i.map(|m| m.0 * 2).sum()) } }\nfn main() {}\n".to_string(),
        ),
        (
            "E0102",
            "return an `enum` of the errors",
            "use std::error::Error;\nfn main() { let e: Box<dyn Error> = \"a\".into(); println!(\"{}\", e.downcast_ref::<std::num::ParseIntError>().is_some()); }\n".to_string(),
        ),
    ];
    for (code, says, src) in &cases {
        let found = match common::project_from_rust(src) {
            Ok((_, diags)) | Err(diags) => diags,
        };
        let first = found
            .first()
            .unwrap_or_else(|| panic!("nothing said of {src}"));
        assert_eq!(first.code, *code, "{}: {src}", first.message);
        assert!(first.message.contains(says), "{}: {src}", first.message);
    }
}

/// What a value of a `dyn Any` is cannot be told where Rust has two types for what is one here,
/// and each thread would need a value of its own for `thread_local!`.
#[test]
fn a_type_that_is_not_known_is_not_asked_for() {
    let show = "use std::any::Any;\nfn show(v: &dyn Any) -> bool { v.is::<i32>() }\n";
    let main = |body: &str| format!("{show}fn main() {{ {body} }}\n");
    let of_trait = "use std::any::Any;\ntrait S { fn as_any(&self) -> &dyn Any; }\nstruct A { inner: i32 }\nimpl S for A { fn as_any(&self) -> &dyn Any { &self.inner } }\nfn main() {}\n";
    let of_error = "fn main() { let e: Box<dyn std::error::Error> = \"a\".into(); println!(\"{}\", e.downcast_ref::<std::num::ParseIntError>().is_some()); }\n";
    let of_thread = "use std::cell::Cell;\nthread_local! { static A: Cell<i32> = Cell::new(0); }\nfn main() { std::thread::spawn(|| A.with(|a| a.set(1))).join().unwrap(); }\n";
    let cases = [
        (main("println!(\"{}\", show(&\"a\"));"), "E0210"),
        (
            main("let n = 5; let is = show(&n); let m: i64 = n; println!(\"{m} {is}\");"),
            "E0210",
        ),
        (
            main("let v: Box<dyn Any> = Box::new(5i32); println!(\"{}\", v.is::<&str>());"),
            "E0005",
        ),
        (of_trait.to_string(), "E0005"),
        (of_error.to_string(), "E0210"),
        (of_thread.to_string(), "E0408"),
    ];
    for (src, code) in cases {
        assert_eq!(diag_codes(&src), [code], "{src}");
    }
}

/// A panic ends the program, so what goes on after one, or does something before the end, is
/// refused with what to write instead.
#[test]
fn nothing_catches_a_panic() {
    for (what, says) in [
        (
            "let r = std::panic::catch_unwind(|| 1); println!(\"{}\", r.is_err());",
            "give a `Result`",
        ),
        (
            "std::panic::set_hook(Box::new(|_| {}));",
            "std::process::exit",
        ),
    ] {
        let src = format!("fn main() {{ {what} }}\n");
        let found = compile(&src).expect_err("it is refused");
        let first = found[0].to_human();
        assert!(
            first.starts_with("error[E0102]: there is no `std::panic::"),
            "{first}"
        );
        assert!(first.contains(says), "{first}");
    }
}
