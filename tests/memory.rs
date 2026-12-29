//! Checker rules for text, arrays and borrows: every error code fires on a
//! minimal program, valid programs stay clean, and each offered fix repairs
//! the program it was offered for.

mod common;

use common::{diag_codes, project_from};
use graft::check;
use graft::parser;
use graft::patch;
use graft::printer;

fn codes(src: &str) -> Vec<String> {
    diag_codes(src)
}

/// Applies the first diagnostic fix and returns the new source text.
fn apply_first_fix(src: &str) -> String {
    let parsed = parser::parse_file(src, 0).expect("parses");
    let proj = project_from(src).expect("parses");
    let diags = check::check_project(&proj);
    let fix = diags
        .iter()
        .find_map(|d| d.fix.as_ref())
        .unwrap_or_else(|| panic!("a diagnostic with a fix in {diags:?}"));
    let items = patch::apply_all(&parsed.items, &fix.patch).expect("fix applies");
    printer::print_file(&items, &parsed.end_comments)
}

const VALID: &str = "\
fn sum(a: &[i64]) -> i64 {
    let mut total = 0;
    let mut i = 0;
    while i < len(a) {
        total = total + a[i];
        i = i + 1;
    }
    return total;
}

fn fill(a: &mut [i64], v: i64) {
    let mut i = 0;
    while i < len(a) {
        a[i] = v;
        i = i + 1;
    }
}

fn pair(a: &[i64], b: &[i64]) -> i64 {
    return a[0] + b[0];
}

fn greet() uses io {
    let msg = \"hello\\n\";
    print_text(msg);
    print(msg[0]);
}

fn main() uses io {
    let mut xs = [0; 8];
    fill(&mut xs, 3);
    let flags: [bool; 3] = [true, false, true];
    print(sum(&xs) + len(flags) + len(\"abc\") + pair(&xs, &xs));
    xs[1] = 5;
    greet();
}
";

#[test]
fn a_program_using_text_arrays_and_borrows_is_clean() {
    assert_eq!(codes(VALID), Vec::<String>::new());
}

#[test]
fn types_are_only_allowed_where_the_memory_model_can_honour_them() {
    // An array that leaves the function that declares it is a list.
    assert!(codes("fn f(a: [i64; 4]) {}\nfn main() { f([1, 2, 3, 4]); }").is_empty());
    assert!(codes("fn f() -> [i64; 2] { return [1, 2]; }").is_empty());
    // A function returns values of its own, and so what it was lent has to be copied.
    assert_eq!(codes("fn f(a: &[i64]) -> &[i64] { return a; }"), ["E0402"]);
    assert!(codes("fn f(a: &[i64]) -> &[i64] { return clone(a); }").is_empty());
    assert!(codes("fn main() { let a: &[i64] = [1]; }").is_empty());
}

#[test]
fn arrays_are_neither_copied_nor_reassigned() {
    let two = "let mut a: [i64; 2] = [1, 2];";
    for rest in [
        "let b = a;",
        "a = [3, 4];",
        "let mut b: [i64; 2] = [2, 2]; a = b;",
    ] {
        assert_eq!(codes(&format!("fn main() {{ {two} {rest} }}")), ["E0402"]);
    }
    // A list that is not declared as an array is a `vec`.
    let list = "fn main() { let mut a = [1, 2]; let b = a; a = [3, 4]; a.push(5); }";
    assert_eq!(codes(list), Vec::<String>::new());
}

#[test]
fn a_list_written_on_the_spot_can_be_lent_and_nested() {
    let lent = "fn f(a: &[i64]) {}\nfn main() { f([1, 2]); f(&[3]); }";
    assert_eq!(codes(lent), Vec::<String>::new());
    let nested = "fn main() { let a = [[1], [2, 3]]; let b = a[1][0]; }";
    assert_eq!(codes(nested), Vec::<String>::new());
}

#[test]
fn a_borrow_has_no_place_inside_of_a_value() {
    assert_eq!(codes("fn main() { let a = [1]; let b = [&a]; }"), ["E0403"]);
    // What a function gives belongs to nobody yet, so the variable has it.
    let made = "fn f() -> string { return \"a\"; }\nfn main() { let b = &f(); }";
    assert_eq!(codes(made), Vec::<String>::new());
    assert_eq!(
        codes("struct S { n: i64 }\nfn main() { let a = 1; let s = S { n: &a }; }"),
        ["E0403"]
    );
}

#[test]
fn a_place_is_borrowed_until_the_last_mention_of_the_variable() {
    let main = |rest: &str| {
        codes(&format!(
            "fn main() uses io {{ let mut v = [[\"a\"]]; {rest} }}"
        ))
    };
    for fine in [
        "let r = &v[0]; print(r); v.clear();",
        "let r = &mut v; r.clear(); let r = &mut v; r.clear(); print(v);",
        "let r = &mut v[0]; r.push(\"b\"); let s = &mut r[0]; s += \"c\"; r.clear(); print(v);",
        "for i in 0..2 { let r = &mut v[0]; r.push(\"b\"); }",
        "let r = &v[0]; if len(r) > 0 { v.clear(); }",
    ] {
        assert_eq!(main(fine), Vec::<String>::new(), "{fine}");
    }
    for wrong in [
        "let r = &v[0]; v.clear(); print(r);",
        "let r = &mut v[0]; print(v); r.clear();",
        "let r = &v; let w = v; print(r);",
        "let r = &v[0]; for i in 0..2 { print(r); v.clear(); }",
        "let r = &mut v[0]; let s = &mut r[0]; v.clear(); s += \"b\";",
        "let r = &mut v[0]; let s = &mut r[0]; r.clear(); s += \"b\";",
        "let r = &v[0]; match r[0] { \"b\" => {} x => { v.clear(); print(x); } }",
    ] {
        assert_eq!(main(wrong), ["E0404"], "{wrong}");
    }
    assert_eq!(main("let r = &v[0]; r.clear();"), ["E0406"]);
    assert_eq!(main("let r = &v[0]; let s = r;"), ["E0604"]);
    assert_eq!(
        codes("fn main() { let v = [1]; let r = &mut v; }"),
        ["E0203"]
    );
}

#[test]
fn one_call_cannot_hold_a_mutable_borrow_next_to_another_borrow_of_the_same_array() {
    let two = "fn two(a: &mut [i64], b: &[i64]) {}\n";
    assert_eq!(
        codes(&format!(
            "{two}fn main() {{ let mut x = [1]; two(&mut x, &x); }}"
        )),
        ["E0404"]
    );
    let shared = "fn two(a: &[i64], b: &[i64]) {}\n";
    assert!(codes(&format!(
        "{shared}fn main() {{ let x = [1]; two(&x, &x); }}"
    ))
    .is_empty());
}

#[test]
fn borrow_kind_and_mutability_must_match_what_is_written() {
    let writer = "fn f(a: &mut [i64]) {}\n";
    assert_eq!(
        codes(&format!("{writer}fn main() {{ let mut x = [1]; f(&x); }}")),
        ["E0405"]
    );
    assert_eq!(codes("fn f(a: &[i64]) { a[0] = 1; }"), ["E0406"]);
    assert_eq!(
        codes("fn g(a: &[i64]) { h(&mut a); }\nfn h(a: &mut [i64]) {}"),
        ["E0406"]
    );
    assert_eq!(codes("fn main() { let a = [1]; a[0] = 2; }"), ["E0203"]);
    assert_eq!(
        codes(&format!("{writer}fn main() {{ let a = [1]; f(&mut a); }}")),
        ["E0203"]
    );
}

#[test]
fn numbers_can_be_neither_indexed_nor_lent_as_a_list() {
    assert_eq!(codes("fn main() { let x = 1; let y = x[0]; }"), ["E0407"]);
    assert_eq!(codes("fn main() { let x = 1; x[0] = 2; }"), ["E0407"]);
    assert_eq!(
        codes("fn f(a: &[i64]) {}\nfn main() { let x = 1; f(&x); }"),
        ["E0201"]
    );
}

#[test]
fn an_array_has_a_length_and_a_list_as_many_elements_as_it_needs() {
    let zeros = |n: usize| vec!["0"; n].join(", ");
    let array = |n: usize, value: &str| format!("fn main() {{ let a: [i64; {n}] = {value}; }}");
    assert_eq!(codes(&array(0, "[0; 0]")), ["E0008"]);
    assert_eq!(codes(&array(4097, "[0; 4097]")), ["E0008"]);
    let long = format!("[{}]", zeros(4097));
    assert_eq!(codes(&array(4097, &long)), ["E0008"]);
    let list = format!("fn main() {{ let a = {long}; let b = [0; 0]; }}");
    assert_eq!(codes(&list), Vec::<String>::new());
}

#[test]
fn array_elements_are_all_the_same() {
    assert_eq!(codes("fn main() { let a = [1, true]; }"), ["E0201"]);
    assert_eq!(codes("fn main() { let a: [i64; 3] = [0; 4]; }"), ["E0201"]);
    assert_eq!(
        codes("fn main() { let mut x = [1, 2]; x[0] = true; }"),
        ["E0201"]
    );
    assert_eq!(
        codes("fn main() { let a = [1]; let b = a[true]; }"),
        ["E0201"]
    );
    assert_eq!(
        codes("fn f(a: &[i64]) {}\nfn main() { let x = [true]; f(&x); }"),
        ["E0201"]
    );
}

#[test]
fn builtins_check_their_arguments_and_cannot_be_redefined() {
    assert_eq!(codes("fn main() uses io { print_text(5); }"), ["E0201"]);
    assert_eq!(codes("fn main() { let n = len(5); }"), ["E0201"]);
    assert_eq!(codes("fn main() { let t = \"a\"[true]; }"), ["E0201"]);
    assert_eq!(codes("fn main() { let a = \"x\" == 1; }"), ["E0201"]);
    assert_eq!(
        codes("fn main() uses io { print_text(\"x\"); }"),
        Vec::<String>::new()
    );
    for name in ["print", "print_text", "len", "format"] {
        assert_eq!(codes(&format!("fn {name}() {{}}")), ["E0103"], "{name}");
    }
}

#[test]
fn unknown_names_in_index_and_borrow_positions_are_reported() {
    assert_eq!(codes("fn main() { let y = zz[0]; }"), ["E0101"]);
    assert_eq!(codes("fn main() { zz[0] = 1; }"), ["E0101"]);
    assert_eq!(
        codes("fn f(a: &[i64]) {}\nfn main() { f(&zz); }"),
        ["E0101"]
    );
}

#[test]
fn a_function_cannot_declare_more_array_than_its_frame_allows() {
    let lets = |n: usize| {
        let body: String = (0..n)
            .map(|i| format!("    let a{i}: [i64; 4096] = [0; 4096];\n"))
            .collect();
        format!("fn main() {{\n{body}}}\n")
    };
    assert!(codes(&lets(16)).is_empty());
    assert_eq!(codes(&lets(17)), ["E0409"]);
}

#[test]
fn borrowing_by_name_gets_a_fix_that_adds_the_borrow() {
    let look = "fn f(a: &[i64]) -> i64 { return len(a); }\n\
               fn main() uses io { let x = [1, 2]; print(f(x) + f(&x)); }\n";
    assert_eq!(codes(look), Vec::<String>::new(), "looking needs no `&`");
    let change = "fn f(a: &mut [i64]) { a[0] = 2; }\n\
               fn main() { let mut x = [1, 2]; f(x); }\n";
    assert_eq!(codes(change), ["E0405"]);
    let fixed = apply_first_fix(change);
    assert!(fixed.contains("f(&mut x)"), "{fixed}");
    assert!(codes(&fixed).is_empty(), "{fixed}");
}

#[test]
fn fixes_repair_kind_mutability_and_signature_mistakes() {
    let kind = "fn f(a: &mut [i64]) { a[0] = 1; }\nfn main() { let mut x = [1]; f(&x); }\n";
    let fixed = apply_first_fix(kind);
    assert!(fixed.contains("f(&mut x)"), "{fixed}");
    assert!(codes(&fixed).is_empty(), "{fixed}");

    let immutable = "fn main() uses io { let a = [1]; a[0] = 2; print(a[0]); }\n";
    let fixed = apply_first_fix(immutable);
    assert!(fixed.contains("let mut a = [1];"), "{fixed}");
    assert!(codes(&fixed).is_empty(), "{fixed}");

    let shared = "fn f(a: &[i64]) { a[0] = 1; }\nfn main() { let mut x = [0]; f(&x); }\n";
    let once = apply_first_fix(shared);
    assert!(once.contains("fn f(a: &mut [i64])"), "{once}");
    let twice = apply_first_fix(&once);
    assert!(codes(&twice).is_empty(), "{twice}");

    let array = "fn main() { let a: [i64; 2] = [1, 2]; let b = a; }\n";
    let fixed = apply_first_fix(array);
    assert!(fixed.contains("let b = clone(&a);"), "{fixed}");
    assert!(codes(&fixed).is_empty(), "{fixed}");
}

#[test]
fn typos_in_index_and_borrow_positions_get_did_you_mean_fixes() {
    let index = "fn main() uses io { let total = [1]; print(totl[0]); }\n";
    let fixed = apply_first_fix(index);
    assert!(fixed.contains("print(total[0])"), "{fixed}");
    assert!(codes(&fixed).is_empty(), "{fixed}");

    let borrow = "fn f(a: &[i64]) {}\nfn main() { let total = [1]; f(&totl); }\n";
    let fixed = apply_first_fix(borrow);
    assert!(fixed.contains("f(&total)"), "{fixed}");
    assert!(codes(&fixed).is_empty(), "{fixed}");
}
