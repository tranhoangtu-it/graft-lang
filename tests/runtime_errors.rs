//! A program that fails says why and where: the reason, and the file, line and
//! function on the error stream, after everything it had printed.

mod common;

use common::{run_full, run_tier, Ran};
use graft::parser::parse_file;
use graft::project::{file_names, SourceFile};

fn fails(src: &str) -> (String, String) {
    let Ran { out, err, code } = run_full(src);
    assert_eq!(code, 101, "{src}\n{err}");
    (out, err)
}

#[test]
fn an_index_error_names_the_index_the_length_and_the_place() {
    let src = "fn third(a: &[i64], i: i64) -> i64 {\n\
        \x20   return a[i];\n\
        }\n\
        \n\
        fn main() uses io {\n\
        \x20   let a = [1, 2];\n\
        \x20   print(third(&a, 1));\n\
        \x20   print(third(&a, 2));\n\
        }\n";
    assert_eq!(
        fails(src),
        (
            "2\n".to_string(),
            "error: index 2 is out of range for length 2\n  at test.gft:2 in third\n".to_string()
        )
    );
}

#[test]
fn the_end_of_the_stack_is_an_error_like_others() {
    let endless = "fn down(n: i64) -> i64 { return down(n + 1) + 1; }\n\
        fn main() uses io { print(\"before\"); print(down(0)); }\n";
    // Freeing a value goes as deep as the value.
    let chain = "enum Chain { End, Link(i64, Chain) }\n\
        fn main() uses io {\n\
            let mut c = Chain::End;\n\
            for i in 0..5000000 { c = Chain::Link(i, c); }\n\
            print(\"before\");\n\
        }\n";
    // Every frame is larger than what the system watches below the stack.
    let wide = "fn down(n: i64) -> i64 {\n\
            let mut a: [i64; 4096] = [n; 4096];\n\
            a[n % 4096] = down(n + 1);\n\
            return a[n % 7];\n\
        }\n\
        fn main() uses io { print(\"before\"); print(down(0)); }\n";
    for src in [endless, chain, wide] {
        for ran in common::run_everywhere("stack", src, "") {
            let why = "error: the stack is full: calls inside of calls go too deep\n";
            assert_eq!((ran.out.as_str(), ran.err.as_str()), ("before\n", why));
            assert_eq!(ran.code, 101);
        }
    }
}

#[test]
fn an_error_in_a_function_put_in_place_of_its_call_keeps_its_own_line() {
    let src = "fn ratio(a: i64, b: i64) -> i64 {\n\
        \x20   return a / b;\n\
        }\n\
        \n\
        fn main() uses io {\n\
        \x20   let z = len(args());\n\
        \x20   print(1);\n\
        \x20   print(ratio(3, z));\n\
        }\n";
    for release in [false, true] {
        let ran = run_tier(src, release);
        let place = "error: division by zero\n  at test.gft:2 in ratio\n";
        assert_eq!((ran.err.as_str(), ran.code), (place, 101));
    }
}

#[test]
fn of_two_errors_the_first_one_is_reported_in_both_builds() {
    let functions = "fn back(a: i64, b: i64) -> i64 { return b - a; }\n\
        fn late(a: i64, b: i64) -> i64 { return 1 / a + b; }\n";
    for call in ["back(list[z + 9], 5 / z)", "late(z, list[z + 9])"] {
        let src = format!(
            "{functions}fn main() uses io {{ let list = [1, 2]; let z = len(args()); print({call}); }}\n"
        );
        for release in [false, true] {
            let ran = run_tier(&src, release);
            assert!(ran.err.starts_with("error: index 9 is out"), "{}", ran.err);
        }
    }
}

#[test]
fn a_negative_index_and_every_kind_of_sequence_are_reported() {
    for (code, reason) in [
        (
            "let mut v: vec<i64> = []; push(&mut v, 5); print(v[-3]);",
            "index -3 is out of range for length 1",
        ),
        (
            "let v: vec<i64> = []; print(v[0]);",
            "index 0 is out of range for length 0",
        ),
        (
            "let mut a = [0; 9]; let i = 9; a[i] = 1; print(a[0]);",
            "index 9 is out of range for length 9",
        ),
        ("print(\"abc\"[3]);", "index 3 is out of range for length 3"),
        (
            "let i = 0 - 9223372036854775807 - 1; let a = [1]; print(a[i]);",
            "index -9223372036854775808 is out of range for length 1",
        ),
    ] {
        let (_, err) = fails(&format!("fn main() uses io {{\n    {code}\n}}\n"));
        assert_eq!(
            err,
            format!("error: {reason}\n  at test.gft:2 in main\n"),
            "{code}"
        );
    }
}

#[test]
fn a_division_by_zero_is_reported_where_it_happens() {
    let src = "fn main() uses io {\n\
        \x20   let z = 0;\n\
        \x20   print(10 / 2);\n\
        \x20   print(1 +\n\
        \x20       2 % z);\n\
        }\n";
    let (out, err) = fails(src);
    assert_eq!(out, "5\n");
    assert_eq!(err, "error: division by zero\n  at test.gft:5 in main\n");
}

#[test]
fn each_failing_place_of_a_function_reports_its_own_line() {
    let program = |which: i64| {
        format!(
            "fn main() uses io {{\n\
            \x20   let a = [1, 2, 3];\n\
            \x20   let k = {which};\n\
            \x20   if k == 0 {{ print(a[k + 3]); }}\n\
            \x20   if k == 1 {{ print(7 / (k - 1)); }}\n\
            \x20   if k == 2 {{ print(a[k * 5]); }}\n\
            \x20   if k == 3 {{ print(7 % (k - 3)); }}\n\
            }}\n"
        )
    };
    let reasons = [
        "index 3 is out of range for length 3",
        "division by zero",
        "index 10 is out of range for length 3",
        "division by zero",
    ];
    for (which, reason) in reasons.iter().enumerate() {
        for release in [false, true] {
            let ran = run_tier(&program(which as i64), release);
            assert_eq!(
                ran.err,
                format!("error: {reason}\n  at test.gft:{} in main\n", which + 4)
            );
        }
    }
}

#[test]
fn everything_printed_before_the_error_arrives_first() {
    // More than the output buffer holds, so part of it was written before.
    let src = "fn main() uses io {\n\
        \x20   let mut i = 0;\n\
        \x20   while true {\n\
        \x20       print(i);\n\
        \x20       print(100000 / (20000 - i));\n\
        \x20       i = i + 1;\n\
        \x20   }\n\
        }\n";
    let (out, err) = fails(src);
    let last = out.lines().last().expect("output");
    assert_eq!(last, "20000");
    assert_eq!(out.lines().count(), 40_001);
    assert_eq!(err, "error: division by zero\n  at test.gft:5 in main\n");
}

#[test]
fn a_text_longer_than_the_output_buffer_keeps_its_place() {
    let long = "0123456789".repeat(6000);
    let src = format!(
        "fn main() uses io {{\n    print(1);\n    print_text(\"{long}\");\n    \
         print_text(\"{long}\");\n    print(2);\n}}\n"
    );
    let ran = run_full(&src);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
    assert!(ran.out == format!("1\n{long}{long}2\n"));
}

#[test]
fn file_names_leave_out_what_all_files_share() {
    let names = |paths: &[&str]| {
        let files: Vec<SourceFile> = paths
            .iter()
            .map(|p| SourceFile::new((*p).to_string(), String::new()))
            .collect();
        file_names(&files)
    };
    assert_eq!(names(&["C:\\work\\app\\main.gft"]), ["main.gft"]);
    assert_eq!(
        names(&["/a/app/main.gft", "/a/app/json/parse.gft"]),
        ["main.gft", "json/parse.gft"]
    );
    assert_eq!(
        names(&["one/a.gft", "two/a.gft"]),
        ["one/a.gft", "two/a.gft"]
    );
    assert_eq!(names(&["main.gft"]), ["main.gft"]);
    assert!(names(&[]).is_empty());
}

#[test]
fn the_parser_notes_the_line_of_every_statement() {
    let parsed = parse_file("// a note\nfn f() {\n    g();\n\n    h();\n}\n", 0).expect("parses");
    let body = &parsed.items[0].kids[3];
    let lines: Vec<u32> = body.kids.iter().map(|s| s.line.get()).collect();
    assert_eq!(lines, [3, 5]);
}

/// Who knows a shared value by its own type could not tell a value of another type in its place.
#[test]
fn another_value_does_not_take_the_place_of_one_that_is_shared() {
    let known = "trait Up { fn up(self: &mut Self); }\nstruct Count { n: i64, name: string }\nfn Count::up(self: &mut Count) { self.n += 1; }\n";
    for change in [
        "*b.borrow_mut() = Count { n: 5, name: \"z\" };",
        "b.replace(Count { n: 5, name: \"z\" });",
    ] {
        let source = format!(
            "{known}fn main() {{\n    let a = arc::new(refcell::new(Count {{ n: 0, name: \"x\" }}));\n    let b: arc<refcell<dyn Up>> = a.clone();\n    {change}\n    print(a.borrow().n);\n}}\n"
        );
        let (_, error) = fails(&source);
        let want = "another value cannot take the place of one that is shared by its own type";
        assert!(error.contains(want), "{change}: {error}");
    }
}
