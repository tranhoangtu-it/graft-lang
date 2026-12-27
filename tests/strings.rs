//! `string`: owned, growable bytes on the heap, read through `&string`. The
//! programs are compiled and run for the system the tests run for (or Linux
//! with `GRAFT_TEST_TARGET=linux`); the ownership and borrow rules are checked
//! on the source.

mod common;

use common::{project_from, run};
use graft::check::check_project;

fn out(src: &str) -> String {
    let (text, code) = run(src);
    assert_eq!(code, 0, "{src}\n{text}");
    text
}

fn codes(src: &str) -> Vec<String> {
    let proj = project_from(src).unwrap_or_else(|d| panic!("{}\n{src}", d.to_human()));
    check_project(&proj).into_iter().map(|d| d.code).collect()
}

fn rejected_with(src: &str, code: &str) {
    let got = codes(src);
    assert!(
        got.iter().any(|c| c == code),
        "wanted {code}, got {got:?}\n{src}"
    );
}

const HELPERS: &str = "fn build(n: i64) -> string {\n\
    let mut s = string_new();\n\
    let mut i = 0;\n\
    while i < n { s = string_push(s, 97 + i % 26); i = i + 1; }\n\
    return s;\n\
}\n\
fn count(s: &string, b: i64) -> i64 {\n\
    let mut n = 0;\n\
    let mut i = 0;\n\
    while i < len(s) {\n\
        if byte_at(s, i) == b { n = n + 1; }\n\
        i = i + 1;\n\
    }\n\
    return n;\n\
}\n";

#[test]
fn a_string_grows_is_read_through_a_borrow_and_freed() {
    let src = format!(
        "{HELPERS}\
         fn work() -> i64 uses io {{\n\
             let s = build(5000);\n\
             print(len(s));\n\
             print(count(&s, 97));\n\
             print(byte_at(s, 4999));\n\
             return 0;\n\
         }}\n\
         fn main() uses io {{\n\
             print(work());\n\
             print(heap_live());\n\
         }}\n"
    );
    // 5000 = 192 full alphabets and 8 letters over, so 'a' occurs 193 times and
    // the last byte is the 8th letter, 'h' = 104.
    assert_eq!(out(&src), "5000\n193\n104\n0\n0\n");
}

const CHECKSUM: &str = "fn checksum(s: &string) -> i64 {\n\
    let mut sum = 0;\n\
    let mut i = 0;\n\
    while i < len(s) { sum = sum + byte_at(s, i) * (i + 1); i = i + 1; }\n\
    return sum;\n\
}\n";

/// What `checksum` computes, for the bytes a program is expected to hold.
fn checksum_of(bytes: &[u8]) -> i64 {
    bytes
        .iter()
        .enumerate()
        .map(|(i, &b)| i64::from(b) * (i as i64 + 1))
        .sum()
}

#[test]
fn every_byte_survives_the_string_growing() {
    // 300 pushes cross three doublings (32, 64, 128, 256 bytes).
    let src = format!(
        "{CHECKSUM}\
         fn main() uses io {{\n\
             let mut s = string_new();\n\
             let mut i = 0;\n\
             while i < 300 {{ s = string_push(s, 1 + (i * 7) % 250); i = i + 1; }}\n\
             print(checksum(&s));\n\
             print(len(s));\n\
         }}\n"
    );
    let bytes: Vec<u8> = (0..300).map(|i| (1 + (i * 7) % 250) as u8).collect();
    assert_eq!(out(&src), format!("{}\n300\n", checksum_of(&bytes)));
}

#[test]
fn a_long_text_appended_to_a_short_string_gets_all_the_room_it_needs() {
    // 150 bytes onto an empty string of 32: the block must grow past 128 at once,
    // and a string grown right after it must not land on top of it.
    let long: String = (0..150u8).map(|i| char::from(b'a' + i % 26)).collect();
    let src = format!(
        "{HELPERS}{CHECKSUM}\
         fn main() uses io {{\n\
             let big = string_from(\"{long}\");\n\
             let other = build(200);\n\
             print(checksum(&big));\n\
             print(checksum(&other));\n\
             print(len(big) + len(other));\n\
         }}\n"
    );
    let other: Vec<u8> = (0..200u8).map(|i| b'a' + i % 26).collect();
    assert_eq!(
        out(&src),
        format!(
            "{}\n{}\n350\n",
            checksum_of(long.as_bytes()),
            checksum_of(&other)
        )
    );
}

#[test]
fn text_is_copied_and_appended_in_order() {
    let src = "fn main() uses io {\n\
        let s = string_append(string_from(\"ab\"), \"cd\");\n\
        let t = string_append(string_new(), \"ünï\");\n\
        print_text(s);\n\
        print_text(\"-\");\n\
        print_text(t);\n\
        print_text(\"\\n\");\n\
        let u = string_append(string_from(\"x\"), \"\");\n\
        print(len(s) + len(t) + len(u));\n\
    }\n";
    // "ünï" is 5 bytes in UTF-8.
    assert_eq!(out(src), "abcd-ünï\n10\n");
}

#[test]
fn only_the_low_eight_bits_of_a_pushed_value_are_kept() {
    let src = "fn main() uses io {\n\
        let mut s = string_new();\n\
        s = string_push(s, 321);\n\
        s = string_push(s, 0 - 191);\n\
        s = string_push(s, 256);\n\
        print(byte_at(s, 0));\n\
        print(byte_at(s, 1));\n\
        print(byte_at(s, 2));\n\
        print(len(s));\n\
    }\n";
    assert_eq!(out(src), "65\n65\n0\n3\n");
}

#[test]
fn reading_past_the_end_of_a_string_traps() {
    let src = "fn main() uses io {\n\
        let s = string_from(\"abc\");\n\
        print(byte_at(s, 2));\n\
        print(byte_at(s, 3));\n\
        print(1);\n\
    }\n";
    assert_eq!(run(src), ("99\n".to_string(), 101));
}

#[test]
fn strings_move_between_variables_and_functions() {
    let src = "fn twice(s: string) -> string {\n\
            let t = string_append(s, \"!\");\n\
            return string_append(t, \"?\");\n\
        }\n\
        fn shout(s: &string) uses io {\n\
            print_text(s);\n\
            print_text(\"\\n\");\n\
        }\n\
        fn consume(s: string) -> i64 { return len(s); }\n\
        fn main() uses io {\n\
            let a = string_from(\"hey\");\n\
            let b = twice(a);\n\
            print(heap_live());\n\
            shout(&b);\n\
            print(consume(b));\n\
            print(heap_live());\n\
        }\n";
    assert_eq!(out(src), "1\nhey!?\n5\n0\n");
}

#[test]
fn a_string_made_every_round_does_not_grow_the_heap() {
    let src = format!(
        "{HELPERS}\
         fn main() uses io {{\n\
             let mut total = 0;\n\
             let mut i = 0;\n\
             while i < 2000 {{\n\
                 let s = build(50);\n\
                 let t = string_append(string_new(), \"zz\");\n\
                 total = total + count(&s, 97) + len(t);\n\
                 i = i + 1;\n\
             }}\n\
             print(total);\n\
             print(heap_live());\n\
         }}\n"
    );
    // 50 letters hold 'a' twice (positions 0 and 26), plus the two bytes of "zz".
    assert_eq!(out(&src), format!("{}\n0\n", 2000 * 4));
}

#[test]
fn a_big_string_is_returned_to_the_system() {
    // 300,000 bytes is past the size the allocator serves from its chunks, so
    // each one is mapped and unmapped on its own.
    let src = format!(
        "{HELPERS}\
         fn main() uses io {{\n\
             let mut total = 0;\n\
             let mut i = 0;\n\
             while i < 10 {{\n\
                 let s = build(300000);\n\
                 total = total + byte_at(s, 299999);\n\
                 i = i + 1;\n\
             }}\n\
             print(total);\n\
             print(heap_live());\n\
         }}\n"
    );
    // 299999 % 26 = 11, so the last byte is the 12th letter, 'l' = 108.
    assert_eq!(out(&src), format!("{}\n0\n", 10 * 108));
}

#[test]
fn a_string_cannot_be_used_after_it_moved() {
    let src = "fn main() uses io {\n\
        let s = string_new();\n\
        let t = string_push(s, 65);\n\
        print(len(s) + len(t));\n\
    }\n";
    assert_eq!(codes(src), ["E0602"]);
}

#[test]
fn a_string_cannot_be_appended_to_itself() {
    let src = "fn main() uses io {\n\
        let s = string_from(\"a\");\n\
        let t = string_append(s, s);\n\
        print(len(t));\n\
    }\n";
    // Reading `s` after the first argument moved it, and lending it while moving it.
    rejected_with(src, "E0602");
}

#[test]
fn a_string_is_dropped_on_the_floor_only_by_mistake() {
    rejected_with("fn main() uses io {\n    string_new();\n}\n", "E0601");
    rejected_with(
        "fn main() uses io {\n    print(len(string_new()));\n}\n",
        "E0607",
    );
    rejected_with(
        "fn main() uses io {\n    let s = string_new();\n    s = string_new();\n    print(len(s));\n}\n",
        "E0603",
    );
}

#[test]
fn a_borrow_of_a_string_cannot_be_kept_or_returned() {
    rejected_with(
        "fn keep(s: &string) -> &string { return s; }\nfn main() uses io {\n    print(1);\n}\n",
        "E0401",
    );
    rejected_with(
        "fn as_text(s: &string) -> text { return s; }\nfn main() uses io {\n    print(1);\n}\n",
        "E0201",
    );
    rejected_with(
        "fn main() uses io {\n    let s = string_new();\n    let r: &string = s;\n    print(len(r));\n}\n",
        "E0401",
    );
    // A text parameter takes text, which can be kept; a string must not stand in for it.
    let to_text = "fn n(t: text) -> i64 { return len(t); }\n\
        fn main() uses io {\n\
            let s = string_new();\n\
            print(n(&s));\n\
        }\n";
    rejected_with(to_text, "E0403");
    let to_text_plain = "fn n(t: text) -> i64 { return len(t); }\n\
        fn main() uses io {\n\
            let s = string_new();\n\
            print(n(s));\n\
        }\n";
    assert_eq!(codes(to_text_plain), ["E0201"]);
}

#[test]
fn a_string_is_borrowed_for_reading_with_an_ampersand() {
    let plain = "fn n(s: &string) -> i64 { return len(s); }\n\
        fn main() uses io {\n\
            let s = string_new();\n\
            print(n(s));\n\
        }\n";
    assert_eq!(codes(plain), ["E0201"]);
    let mutable = "fn n(s: &string) -> i64 { return len(s); }\n\
        fn main() uses io {\n\
            let s = string_new();\n\
            print(n(&mut s));\n\
        }\n";
    rejected_with(mutable, "E0405");
    let not_a_string = "fn n(s: &string) -> i64 { return len(s); }\n\
        fn main() uses io {\n\
            let v = vec_new();\n\
            print(n(&v));\n\
        }\n";
    rejected_with(not_a_string, "E0407");
    let passed_on = "fn inner(s: &string) -> i64 { return len(s); }\n\
        fn outer(s: &string) -> i64 { return inner(s) + inner(&s); }\n\
        fn main() uses io {\n\
            let s = string_from(\"abc\");\n\
            print(outer(&s));\n\
        }\n";
    assert!(codes(passed_on).is_empty(), "{:?}", codes(passed_on));
}

#[test]
fn what_a_function_borrows_cannot_be_moved_by_the_same_call() {
    let string = "fn two(a: &string, b: string) -> i64 { return len(a) + len(b); }\n\
        fn main() uses io {\n\
            let s = string_new();\n\
            print(two(&s, string_push(s, 65)));\n\
        }\n";
    rejected_with(string, "E0608");
    let vec = "fn two(a: &[i64], b: vec) -> i64 { return len(a) + len(b); }\n\
        fn main() uses io {\n\
            let v = vec_new();\n\
            print(two(&v, vec_push(v, 1)));\n\
        }\n";
    rejected_with(vec, "E0608");
    let looked_at = "fn take(s: string) -> i64 { return len(s); }\n\
        fn main() uses io {\n\
            let s = string_from(\"abc\");\n\
            print(byte_at(s, take(s)));\n\
        }\n";
    rejected_with(looked_at, "E0608");
}

#[test]
fn strings_stay_out_of_structs_and_comparisons() {
    rejected_with(
        "struct Named { name: string }\nfn main() uses io {\n    print(1);\n}\n",
        "E0502",
    );
    rejected_with(
        "fn main() uses io {\n    let a = string_new();\n    let b = string_new();\n    print(a == b);\n}\n",
        "E0201",
    );
}

#[test]
fn the_readers_take_text_and_strings_and_nothing_else() {
    rejected_with("fn main() uses io {\n    print_text(5);\n}\n", "E0201");
    let ok = "fn main() uses io {\n\
        let s = string_from(\"hi\");\n\
        print_text(s);\n\
        print_text(\"!\\n\");\n\
        print(byte_at(\"hi\", 1));\n\
        print(byte_at(s, 0));\n\
    }\n";
    assert_eq!(out(ok), "hi!\n105\n104\n");
}
