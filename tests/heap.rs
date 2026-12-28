//! `vec`: a growable array on the heap with one owner. These programs are
//! compiled and run for the system the tests run for (or Linux with
//! `GRAFT_TEST_TARGET=linux`); the ownership rules are checked on the source.

mod common;

use common::{project_from, run};
use graft::check::check_project;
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

const FILL: &str = "fn fill(n: i64) -> vec {\n\
    let mut v = vec_new();\n\
    let mut i = 0;\n\
    while i < n { v = vec_push(v, i * 3); i = i + 1; }\n\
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
            let mut v = vec_new();\n\
            v = vec_push(v, 1);\n\
            v = vec_push(v, 2);\n\
            v = vec_push(v, 3);\n\
            v[0] = 10;\n\
            poke(&mut v, 2, 30);\n\
            print(v[0] + v[1] + v[2]);\n\
        }\n";
    assert_eq!(out(src), "42\n");
}

#[test]
fn indexing_a_vec_past_its_length_traps() {
    let src = "fn main() uses io {\n\
        let mut v = vec_new();\n\
        v = vec_push(v, 7);\n\
        print(v[0]);\n\
        print(v[1]);\n\
        print(99);\n\
    }\n";
    assert_eq!(run(src), ("7\n".to_string(), 101));
}

#[test]
fn every_path_out_of_a_function_frees_what_it_owns() {
    let src = "fn pick(n: i64) -> i64 {\n\
            let a = vec_push(vec_new(), n);\n\
            if n > 5 {\n\
                let b = vec_push(vec_new(), 1);\n\
                return a[0] + b[0];\n\
            }\n\
            let c = vec_push(vec_new(), 2);\n\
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
         fn twice(v: vec) -> vec {{\n\
             let mut w = v;\n\
             w = vec_push(w, 1000);\n\
             return w;\n\
         }}\n\
         fn consume(v: vec) -> i64 {{ return len(v); }}\n\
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
fn big_vecs_are_returned_to_the_system() {
    // 100,000 elements is 800 KB: past the size the allocator serves from its
    // chunks, so each one is mapped and unmapped on its own.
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

#[test]
fn using_a_moved_vec_is_an_error() {
    let src = "fn eat(v: vec) -> i64 { return len(v); }\n\
        fn main() uses io {\n\
            let v = vec_new();\n\
            let n = eat(v);\n\
            print(n + len(v));\n\
        }\n";
    assert_eq!(codes(src), ["E0602"]);
}

#[test]
fn moving_on_one_path_only_is_an_error() {
    let src = "fn eat(v: vec) -> i64 { return len(v); }\n\
        fn main() uses io {\n\
            let v = vec_new();\n\
            if true { print(eat(v)); }\n\
        }\n";
    assert_eq!(codes(src), ["E0604"]);
    let both = "fn eat(v: vec) -> i64 { return len(v); }\n\
        fn main() uses io {\n\
            let v = vec_new();\n\
            if true { print(eat(v)); } else { print(eat(v)); }\n\
        }\n";
    assert!(codes(both).is_empty());
}

#[test]
fn moving_inside_a_loop_is_an_error_unless_it_is_given_back() {
    let bad = "fn eat(v: vec) -> i64 { return len(v); }\n\
        fn main() uses io {\n\
            let v = vec_new();\n\
            let mut i = 0;\n\
            while i < 3 { print(eat(v)); i = i + 1; }\n\
        }\n";
    assert_eq!(codes(bad), ["E0605"]);
    let good = "fn main() uses io {\n\
            let mut v = vec_new();\n\
            let mut i = 0;\n\
            while i < 3 { v = vec_push(v, i); i = i + 1; }\n\
            print(len(v));\n\
        }\n";
    assert!(codes(good).is_empty());
}

#[test]
fn a_vec_cannot_be_dropped_on_the_floor_or_overwritten() {
    let discarded = "fn main() uses io {\n    vec_new();\n}\n";
    assert_eq!(codes(discarded), ["E0601"]);
    let overwritten = "fn main() uses io {\n\
        let mut v = vec_new();\n\
        v = vec_new();\n\
        print(len(v));\n\
    }\n";
    assert_eq!(codes(overwritten), ["E0603"]);
    let hidden = "fn main() uses io {\n\
        let v = vec_new();\n\
        let v = 5;\n\
        print(v);\n\
    }\n";
    assert_eq!(codes(hidden), ["E0606"]);
}

#[test]
fn a_vec_made_on_the_spot_cannot_only_be_looked_at() {
    let src = "fn main() uses io {\n    print(len(vec_new()));\n}\n";
    assert_eq!(codes(src), ["E0607"]);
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
        let diags = check_project(&project);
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
fn a_branch_that_returns_may_move_what_the_others_keep() {
    let src = "fn eat(v: vec) -> i64 { return len(v) + 100; }\n\
        fn pick(n: i64) -> i64 {\n\
            let mut v = vec_new();\n\
            v = vec_push(v, 5);\n\
            v = vec_push(v, 6);\n\
            if n > 0 {\n\
                return eat(v);\n\
            }\n\
            v = vec_push(v, 7);\n\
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
    let src = "fn show(v: vec) uses io { print(len(v)); }\n\
        fn ignore(v: vec) { }\n\
        fn main() uses io {\n\
            let a = vec_push(vec_new(), 1);\n\
            let b = vec_push(vec_push(vec_new(), 1), 2);\n\
            show(a);\n\
            print(heap_live());\n\
            ignore(b);\n\
            print(heap_live());\n\
        }\n";
    assert_eq!(out(src), "1\n1\n0\n");
}

#[test]
fn an_else_branch_that_returns_may_move_what_the_then_branch_keeps() {
    let src = "fn eat(v: vec) -> i64 { return len(v) + 100; }\n\
        fn pick(n: i64) -> i64 {\n\
            let mut v = vec_new();\n\
            v = vec_push(v, 5);\n\
            if n > 0 {\n\
                v = vec_push(v, 6);\n\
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
