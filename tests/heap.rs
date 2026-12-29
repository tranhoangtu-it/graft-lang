//! `vec`: a growable array on the heap with one owner. These programs are
//! compiled and run for the system the tests run for (or Linux with
//! `GRAFT_TEST_TARGET=linux`); the ownership rules are checked on the source.

mod common;

use common::{project_from, run};
use graft::check::{check_library, check_project, signatures};
use graft::link::Os;

fn out(src: &str) -> String {
    let (text, code) = run(src);
    assert_eq!(code, 0, "{src}\n{text}");
    text
}

fn codes(src: &str) -> Vec<String> {
    let proj = project_from(src).unwrap_or_else(|d| panic!("{}\n{src}", d.to_human()));
    check_project(&proj).into_iter().map(|d| d.code).collect()
}

const FILL: &str = "fn fill(n: i64) -> vec<i64> {\n\
    let mut v: vec<i64> = [];\n\
    let mut i = 0;\n\
    while i < n { push(&mut v, i * 3); i = i + 1; }\n\
    return v;\n\
}\n\
fn sum(v: &[i64]) -> i64 {\n\
    let mut s = 0;\n\
    let mut i = 0;\n\
    while i < len(v) { s = s + v[i]; i = i + 1; }\n\
    return s;\n\
}\n";

#[test]
fn a_vec_grows_is_indexed_borrowed_and_freed() {
    let src = format!(
        "{FILL}\
         fn work() -> i64 {{\n\
             let v = fill(1000);\n\
             return sum(&v) + v[999] + len(v);\n\
         }}\n\
         fn main() uses io {{\n\
             print(heap_live());\n\
             print(work());\n\
             print(heap_live());\n\
         }}\n"
    );
    // sum 3*(0..999) = 1498500, v[999] = 2997, len = 1000
    assert_eq!(out(&src), "0\n1502497\n0\n");
}

#[test]
fn elements_are_written_through_the_vec_and_through_a_borrow() {
    let src = "fn poke(a: &mut [i64], i: i64, x: i64) { a[i] = x; }\n\
        fn main() uses io {\n\
            let mut v: vec<i64> = [];\n\
            push(&mut v, 1);\n\
            push(&mut v, 2);\n\
            push(&mut v, 3);\n\
            v[0] = 10;\n\
            poke(&mut v, 2, 30);\n\
            print(v[0] + v[1] + v[2]);\n\
        }\n";
    assert_eq!(out(src), "42\n");
}

#[test]
fn indexing_a_vec_past_its_length_traps() {
    let src = "fn main() uses io {\n\
        let mut v: vec<i64> = [];\n\
        push(&mut v, 7);\n\
        print(v[0]);\n\
        print(v[1]);\n\
        print(99);\n\
    }\n";
    assert_eq!(run(src), ("7\n".to_string(), 101));
}

#[test]
fn every_path_out_of_a_function_frees_what_it_owns() {
    let src = "fn pick(n: i64) -> i64 {\n\
            let a = [n + 0, n];\n\
            if n > 5 {\n\
                let mut b: vec<i64> = [];\n\
                push(&mut b, 1);\n\
                return a[0] + b[0];\n\
            }\n\
            let c: vec<i64> = [2, n];\n\
            if n > 2 { return c[0]; }\n\
            return a[0];\n\
        }\n\
        fn main() uses io {\n\
            print(pick(9));\n\
            print(heap_live());\n\
            print(pick(4));\n\
            print(heap_live());\n\
            print(pick(1));\n\
            print(heap_live());\n\
        }\n";
    assert_eq!(out(src), "10\n0\n2\n0\n1\n0\n");
}

#[test]
fn vecs_move_between_variables_and_functions() {
    let src = format!(
        "{FILL}\
         fn twice(v: vec<i64>) -> vec<i64> {{\n\
             let mut w = v;\n\
             push(&mut w, 1000);\n\
             return w;\n\
         }}\n\
         fn consume(v: vec<i64>) -> i64 {{ return len(v); }}\n\
         fn main() uses io {{\n\
             let a = fill(10);\n\
             let b = twice(a);\n\
             print(heap_live());\n\
             print(consume(b));\n\
             print(heap_live());\n\
         }}\n"
    );
    assert_eq!(out(&src), "1\n11\n0\n");
}

#[test]
fn a_loop_that_allocates_every_round_does_not_grow_the_heap() {
    let src = format!(
        "{FILL}\
         fn main() uses io {{\n\
             let mut total = 0;\n\
             let mut i = 0;\n\
             while i < 3000 {{\n\
                 let v = fill(40);\n\
                 total = total + sum(&v);\n\
                 i = i + 1;\n\
             }}\n\
             print(total);\n\
             print(heap_live());\n\
         }}\n"
    );
    assert_eq!(out(&src), format!("{}\n0\n", 3000 * 3 * (39 * 40 / 2)));
}

#[test]
fn big_vecs_are_freed_and_their_memory_is_used_again() {
    // 100,000 elements are 800 KB, more than a page of the heap holds, so each list has
    // memory of its own.
    let src = format!(
        "{FILL}\
         fn main() uses io {{\n\
             let mut i = 0;\n\
             let mut total = 0;\n\
             while i < 20 {{\n\
                 let v = fill(100000);\n\
                 total = total + v[99999];\n\
                 i = i + 1;\n\
             }}\n\
             print(total);\n\
             print(heap_live());\n\
         }}\n"
    );
    assert_eq!(out(&src), format!("{}\n0\n", 20 * 299997));
}

/// Freed blocks of up to 32 MiB in all wait for the next list that needs one. What is more
/// than that goes back to the system at once.
#[test]
fn large_blocks_go_back_to_the_system() {
    let src = format!(
        "{FILL}\
         fn main() uses io {{\n\
             let mut i = 0;\n\
             while i < 3 {{\n\
                 let v = fill(6000000);\n\
                 i = i + v[0] + 1;\n\
             }}\n\
             print(heap_kept() <= 33554432);\n\
             print(heap_live());\n\
         }}\n"
    );
    assert_eq!(out(&src), "true\n0\n");
}

#[test]
fn using_a_moved_vec_is_an_error() {
    let src = "fn eat(v: vec<i64>) -> i64 { return len(v); }\n\
        fn main() uses io {\n\
            let v: vec<i64> = [];\n\
            let n = eat(v);\n\
            print(n + len(v));\n\
        }\n";
    assert_eq!(codes(src), ["E0602"]);
}

#[test]
fn what_moved_on_one_path_is_freed_on_the_other_and_gone_after_both() {
    let program = |after: &str| {
        format!(
            "fn eat(v: vec<i64>) -> i64 {{ return len(v); }}\n\
             fn f(n: i64) uses io {{\n\
                 let mut v: vec<i64> = [];\n\
                 push(&mut v, n);\n\
                 if n > 1 {{ print(eat(v)); }}\n\
                 {after}\n\
             }}\n\
             fn main() uses io {{ f(1); print(heap_live()); f(2); print(heap_live()); }}\n"
        )
    };
    assert_eq!(out(&program("")), "0\n1\n0\n");
    assert_eq!(codes(&program("print(len(v));")), ["E0602"]);
    let renewed = "v = [];\n    print(len(v));";
    assert_eq!(out(&program(renewed)), "0\n0\n1\n0\n0\n");
}

#[test]
fn moving_inside_a_loop_is_an_error_unless_it_is_given_back() {
    let bad = "fn eat(v: vec<i64>) -> i64 { return len(v); }\n\
        fn main() uses io {\n\
            let v: vec<i64> = [];\n\
            let mut i = 0;\n\
            while i < 3 { print(eat(v)); i = i + 1; }\n\
        }\n";
    assert_eq!(codes(bad), ["E0605"]);
    let good = "fn main() uses io {\n\
            let mut v: vec<i64> = [];\n\
            let mut i = 0;\n\
            while i < 3 { push(&mut v, i); i = i + 1; }\n\
            print(len(v));\n\
        }\n";
    assert!(codes(good).is_empty());
}

#[test]
fn what_an_earlier_round_moved_away_is_gone_after_a_break() {
    let program = |body: &str| {
        format!(
            "fn eat(v: vec<string>) -> i64 {{ return len(v); }}\n\
             fn main() uses io {{\n\
                 let mut v: vec<string> = [\"a\", \"b\"];\n\
                 let mut n = 0;\n\
                 {body}\n\
                 print(v);\n\
             }}\n"
        )
    };
    let moved_after = "if n >= 1 { break; } v = [\"c\"]; print(eat(v)); n += 1;";
    for head in ["loop", "while true"] {
        let src = program(&format!("{head} {{ {moved_after} }}"));
        assert_eq!(codes(&src), ["E0602"], "{head}");
    }
    let given_first = "loop { v = [\"c\"]; if n >= 1 { break; } print(eat(v)); n += 1; }";
    assert_eq!(out(&program(given_first)), "1\n[\"c\"]\n");
    let looked_at = "loop { if n >= 1 { break; } v = [\"c\"]; for x in v { print(x); } n += 1; }";
    assert_eq!(out(&program(looked_at)), "c\n[\"c\"]\n");
}

#[test]
fn what_a_loop_or_an_arm_hands_on_cannot_be_used_again() {
    let program = |body: &str| {
        format!(
            "fn eat(v: vec<string>) -> i64 {{ return len(v); }}\n\
             fn main() uses io {{\n\
                 let mut v: vec<string> = [\"a\", \"b\"];\n\
                 let mut out: vec<string> = [];\n\
                 let o = some(\"x\");\n\
                 {body}\n\
             }}\n"
        )
    };
    let cases = [
        ("for x in v { push(&mut out, x); } print(v);", "E0602"),
        ("for x in v { print(len(v)); push(&mut out, x); }", "E0604"),
        ("for x in v { print(x); push(&mut v, \"c\"); }", "E0404"),
        ("for x in v { print(len(v)); v = []; }", "E0404"),
        ("for x in v { v = [x]; } print(v);", "E0602"),
        ("for x in v { print(x); print(eat(v)); break; }", "E0602"),
        (
            "match o { some(x) => push(&mut out, x), none => {} } print(o);",
            "E0602",
        ),
        (
            "for i in 0..2 { for x in v { push(&mut out, x); } }",
            "E0605",
        ),
    ];
    for (body, code) in cases {
        assert_eq!(codes(&program(body)), [code], "{body}");
    }
    let fine = "for x in v { print(x); } print(eat(v));";
    assert_eq!(out(&program(fine)), "a\nb\n2\n");
}

#[test]
fn a_vec_that_is_ignored_overwritten_or_shadowed_is_freed() {
    let src = format!(
        "{FILL}\
         fn main() uses io {{\n\
             let _ = fill(3);\n\
             print(heap_live());\n\
             let mut v = fill(4);\n\
             v = fill(5);\n\
             print(heap_live());\n\
             let v = len(v);\n\
             print(v);\n\
             print(heap_live());\n\
             print(len(fill(6)) + sum(fill(2)));\n\
             print(heap_live());\n\
         }}\n"
    );
    // The hidden `v` lives to the end of its block, the temporaries do not.
    assert_eq!(out(&src), "0\n1\n5\n1\n9\n1\n");
    // Nothing says what an empty list would hold.
    let unknown = "fn main() uses io {\n    print(len([]));\n}\n";
    assert_eq!(codes(unknown), ["E0210"]);
}

#[test]
fn the_runtime_names_belong_to_the_runtime() {
    assert_eq!(
        codes("fn __alloc() {}\nfn main() uses io {\n    print(1);\n}\n"),
        ["E0103"]
    );
    assert_eq!(
        codes("fn main() uses io {\n    print(__heap());\n}\n"),
        ["E0102"]
    );
}

#[test]
fn the_prelude_itself_checks_and_compiles() {
    for os in [Os::Windows, Os::Linux] {
        let project = graft::prelude::project(os).expect("parses");
        let diags = check_library(&project);
        assert!(diags.is_empty(), "{}", diags[0].to_human());
    }
}

#[test]
fn many_live_blocks_span_several_chunks() {
    // Each frame holds a 64 KiB block, so 40 frames need more than two
    // 1 MiB chunks, and everything is given back on the way out.
    let src = format!(
        "{FILL}\
         fn deep(n: i64) -> i64 {{\n\
             let v = fill(3000);\n\
             if n == 0 {{ return sum(&v); }}\n\
             return sum(&v) + deep(n - 1);\n\
         }}\n\
         fn main() uses io {{\n\
             print(deep(40));\n\
             print(heap_live());\n\
             print(deep(40));\n\
             print(heap_live());\n\
         }}\n"
    );
    let one = 3 * 3000 * 2999 / 2;
    let want = format!("{}\n0\n{}\n0\n", 41 * one, 41 * one);
    assert_eq!(out(&src), want);
}

#[test]
fn what_an_expression_reads_stays_as_it_is_until_it_is_read() {
    let with = |body: &str| {
        codes(&format!(
            "fn renew(s: &mut string) -> string {{ s = \"new\" + \"one\"; return \"r\"; }}\n\
             fn eat(s: string) -> string {{ return s; }}\n\
             fn main() uses io {{ let mut s = \"a\" + \"b\"; let mut v = [\"c\" + \"d\"]; {body} }}\n"
        ))
    };
    for reads_what_is_gone in [
        "print(s == renew(&mut s));",
        "print(s + renew(&mut s));",
        "print(s < eat(s));",
        "print(\"{} {}\", s, renew(&mut s));",
        "print(\"{} {}\", s, eat(s));",
        "print(\"{} {}\", v[0], renew(&mut v[0]));",
        "assert_eq(s, renew(&mut s));",
        "assert(false, \"{} {}\", s, eat(s));",
        "s += renew(&mut s);",
    ] {
        assert_eq!(with(reads_what_is_gone), ["E0404"], "{reads_what_is_gone}");
    }
    for fine in [
        "print(renew(&mut s) == s);",
        "print(\"{} {}\", renew(&mut s), s);",
        "print(\"{} {}\", len(s), renew(&mut s));",
        "print(\"{} {}\", v[0], renew(&mut s));",
        "print(s + s == s + s);",
    ] {
        assert_eq!(with(fine), Vec::<String>::new(), "{fine}");
    }
}

#[test]
fn a_type_that_grows_without_an_end_is_an_error() {
    for (src, name) in [
        (
            "struct A<T> { x: T, a: option<A<vec<T>>> }\n\
             fn main() uses io { let a: A<i64> = A { x: 1, a: none }; print(a); }\n",
            "the type `A`",
        ),
        (
            "fn f<T>(x: T, n: i64) -> i64 { let v: vec<T> = [x]; return f(v, n - 1); }\n\
             fn main() uses io { print(f(1, 3)); }\n",
            "the function `f`",
        ),
        (
            "struct P<A, B> { a: A, b: B }\n\
             fn f<T>(x: T, n: i64) -> i64 { return f(P { a: clone(&x), b: x }, n); }\n\
             fn main() uses io { print(f(1, 3)); }\n",
            "the function `f`",
        ),
    ] {
        let project = project_from(src).expect("it parses");
        assert_eq!(codes(src), Vec::<String>::new());
        let sigs = signatures(&project.items);
        let built = graft::build::compile(Os::Windows, &project.items, &sigs, "main");
        let msg = built.err().expect("there is no end to it");
        assert!(
            msg.contains(name) && msg.contains("without an end"),
            "{msg}"
        );
    }
}

#[test]
fn a_branch_that_returns_may_move_what_the_others_keep() {
    let src = "fn eat(v: vec<i64>) -> i64 { return len(v) + 100; }\n\
        fn pick(n: i64) -> i64 {\n\
            let mut v: vec<i64> = [];\n\
            push(&mut v, 5);\n\
            push(&mut v, 6);\n\
            if n > 0 {\n\
                return eat(v);\n\
            }\n\
            push(&mut v, 7);\n\
            return len(v);\n\
        }\n\
        fn main() uses io {\n\
            print(pick(1));\n\
            print(heap_live());\n\
            print(pick(0));\n\
            print(heap_live());\n\
        }\n";
    assert_eq!(out(src), "102\n0\n3\n0\n");
}

#[test]
fn a_function_without_return_frees_the_vecs_it_was_given() {
    let src = "fn show(v: vec<i64>) uses io { print(len(v)); }\n\
        fn ignore(v: vec<i64>) { }\n\
        fn main() uses io {\n\
            let mut a: vec<i64> = [];\n\
            push(&mut a, 1);\n\
            let mut b: vec<i64> = [];\n\
            append(&mut b, &a);\n\
            show(a);\n\
            print(heap_live());\n\
            ignore(b);\n\
            print(heap_live());\n\
        }\n";
    assert_eq!(out(src), "1\n1\n0\n");
}

#[test]
fn an_else_branch_that_returns_may_move_what_the_then_branch_keeps() {
    let src = "fn eat(v: vec<i64>) -> i64 { return len(v) + 100; }\n\
        fn pick(n: i64) -> i64 {\n\
            let mut v: vec<i64> = [];\n\
            push(&mut v, 5);\n\
            if n > 0 {\n\
                push(&mut v, 6);\n\
            } else {\n\
                return eat(v);\n\
            }\n\
            return len(v);\n\
        }\n\
        fn main() uses io {\n\
            print(pick(1));\n\
            print(heap_live());\n\
            print(pick(0));\n\
            print(heap_live());\n\
        }\n";
    assert_eq!(out(src), "2\n0\n101\n0\n");
}
