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
    let mut s: string = \"\";\n\
    let mut i = 0;\n\
    while i < n { push(&mut s, 97 + i % 26); i = i + 1; }\n\
    return s;\n\
}\n\
fn count(s: &string, b: i64) -> i64 {\n\
    let mut n = 0;\n\
    let mut i = 0;\n\
    while i < len(s) {\n\
        if s[i] == b { n = n + 1; }\n\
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
             print(s[4999]);\n\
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
    while i < len(s) { sum = sum + s[i] * (i + 1); i = i + 1; }\n\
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
             let mut s: string = \"\";\n\
             let mut i = 0;\n\
             while i < 300 {{ push(&mut s, 1 + (i * 7) % 250); i = i + 1; }}\n\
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
             let big = \"{long}\";\n\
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
        let mut s = \"ab\";\n\
        append(&mut s, \"cd\");\n\
        let mut t = \"\";\n\
        append(&mut t, \"ünï\");\n\
        print_text(s);\n\
        print_text(\"-\");\n\
        print_text(t);\n\
        print_text(\"\\n\");\n\
        let mut u = \"x\";\n\
        append(&mut u, \"\");\n\
        print(len(s) + len(t) + len(u));\n\
    }\n";
    // "ünï" is 5 bytes in UTF-8.
    assert_eq!(out(src), "abcd-ünï\n10\n");
}

#[test]
fn a_string_takes_bytes_and_characters_and_nothing_else() {
    let main = |rest: &str| {
        let src = format!(
            "fn main() uses io {{ let mut s: string = \"\"; let mut n = len(args()); {rest} print(codes(s)); }}"
        );
        let ran = common::run_full(&src);
        let error = ran.err.lines().next().unwrap_or("").to_string();
        (ran.out, error, ran.code)
    };
    let fine = "s.push(0); s.push(255); s.push_char(0); s.push_char(0x10FFFF); s.push_char('é');";
    let codes = "[0, 65533, 0, 1114111, 233]\n".to_string();
    assert_eq!(main(fine), (codes, String::new(), 0));
    for (n, call, why) in [
        (
            256,
            "push",
            "256 is no byte, which goes from 0 to 255; `push_char` adds a character",
        ),
        (
            -1,
            "push",
            "-1 is no byte, which goes from 0 to 255; `push_char` adds a character",
        ),
        (0xD800, "push_char", "no character has the number 55296"),
        (0x110000, "push_char", "no character has the number 1114112"),
        (-5, "push_char", "no character has the number -5"),
    ] {
        let wrong = main(&format!("n += {n}; s.{call}(n);"));
        assert_eq!(wrong, (String::new(), format!("error: {why}"), 101));
    }
}

#[test]
fn reading_past_the_end_of_a_string_traps() {
    let src = "fn main() uses io {\n\
        let s = \"abc\";\n\
        print(s[2]);\n\
        print(s[3]);\n\
        print(1);\n\
    }\n";
    assert_eq!(run(src), ("99\n".to_string(), 101));
}

#[test]
fn strings_move_between_variables_and_functions() {
    let src = "fn twice(s: string) -> string {\n\
            let mut t = s;\n\
            append(&mut t, \"!\");\n\
            return t + \"?\";\n\
        }\n\
        fn shout(s: &string) uses io {\n\
            print_text(s);\n\
            print_text(\"\\n\");\n\
        }\n\
        fn consume(s: string) -> i64 { return len(s); }\n\
        fn main() uses io {\n\
            let a = \"hey\";\n\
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
                 let t = \"z\" + \"z\";\n\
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
                 total = total + s[299999];\n\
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
        let s = \"\";\n\
        let t = s;\n\
        print(len(s) + len(t));\n\
    }\n";
    assert_eq!(codes(src), ["E0602"]);
}

#[test]
fn a_string_cannot_be_appended_to_itself() {
    for second in ["s", "&s"] {
        let src = format!(
            "fn main() uses io {{\n    let mut s = \"a\";\n    append(&mut s, {second});\n    print(s);\n}}\n"
        );
        rejected_with(&src, "E0404");
    }
    let copied = "fn main() uses io {\n\
        let mut s = \"ab\";\n\
        let t = clone(&s);\n\
        append(&mut s, t);\n\
        s = s + s;\n\
        append(&mut s, s + \"!\");\n\
        print(s);\n\
    }\n";
    assert_eq!(out(copied), "abababababababab!\n");
}

#[test]
fn a_borrow_of_a_string_cannot_be_kept_or_returned() {
    rejected_with(
        "fn keep(s: &string) -> &string { return s; }\nfn main() uses io {\n    print(1);\n}\n",
        "E0604",
    );
    rejected_with(
        "fn owned(s: &string) -> string { return s; }\nfn main() uses io {\n    print(1);\n}\n",
        "E0604",
    );
    // Such a variable has the string itself.
    let own =
        "fn main() uses io {\n    let s = \"\";\n    let r: &string = s;\n    print(len(r));\n}\n";
    assert!(codes(own).is_empty(), "{:?}", codes(own));
    // A parameter that keeps the string takes the string itself.
    let lent = "fn n(t: string) -> i64 { return len(t); }\n\
        fn main() uses io {\n\
            let s = \"\";\n\
            print(n(&s));\n\
        }\n";
    rejected_with(lent, "E0405");
}

#[test]
fn a_string_is_borrowed_for_reading_with_or_without_an_ampersand() {
    let plain = "fn n(s: &string) -> i64 { return len(s); }\n\
        fn main() uses io {\n\
            let s = \"\";\n\
            print(n(s));\n\
        }\n";
    assert!(codes(plain).is_empty(), "{:?}", codes(plain));
    let mutable = "fn n(s: &string) -> i64 { return len(s); }\n\
        fn main() uses io {\n\
            let s = \"\";\n\
            print(n(&mut s));\n\
        }\n";
    rejected_with(mutable, "E0405");
    let not_a_string = "fn n(s: &string) -> i64 { return len(s); }\n\
        fn main() uses io {\n\
            let v: vec<i64> = [];\n\
            print(n(&v));\n\
        }\n";
    rejected_with(not_a_string, "E0201");
    let passed_on = "fn inner(s: &string) -> i64 { return len(s); }\n\
        fn outer(s: &string) -> i64 { return inner(s) + inner(&s); }\n\
        fn main() uses io {\n\
            let s = \"abc\";\n\
            print(outer(&s));\n\
        }\n";
    assert!(codes(passed_on).is_empty(), "{:?}", codes(passed_on));
}

#[test]
fn what_a_function_borrows_cannot_be_moved_by_the_same_call() {
    let string = "fn two(a: &string, b: string) -> i64 { return len(a) + len(b); }\n\
        fn main() uses io {\n\
            let s = \"\";\n\
            print(two(&s, s));\n\
        }\n";
    rejected_with(string, "E0404");
    let vec = "fn two(a: &[i64], b: i64) -> i64 { return len(a) + b; }\n\
        fn main() uses io {\n\
            let mut v: vec<i64> = [1];\n\
            print(two(&v, pop_or(&mut v)));\n\
        }\n\
        fn pop_or(v: &mut vec<i64>) -> i64 { push(&mut v, 2); return 0; }\n";
    rejected_with(vec, "E0404");
    let looked_at = "fn take(s: string) -> i64 { return len(s); }\n\
        fn main() uses io {\n\
            let s = \"abc\";\n\
            print(s[take(s)]);\n\
        }\n";
    rejected_with(looked_at, "E0404");
}

#[test]
fn strings_live_in_structs_and_compare_by_their_bytes() {
    let src = "struct Named { name: string, rank: i64 }\n\
        fn main() uses io {\n\
            let a = Named { name: \"b\" + \"o\", rank: 1 };\n\
            let b = Named { name: \"bo\", rank: 2 };\n\
            print(a.name == b.name);\n\
            print(a == b);\n\
            print(a < b);\n\
            print(\"abc\" < \"abd\" && \"ab\" < \"abc\" && \"b\" > \"abc\");\n\
        }\n";
    assert_eq!(out(src), "true\nfalse\ntrue\ntrue\n");
}

#[test]
fn the_readers_take_text_and_strings_and_nothing_else() {
    rejected_with("fn main() uses io {\n    print_text(5);\n}\n", "E0201");
    let ok = "fn main() uses io {\n\
        let s = \"hi\";\n\
        print_text(s);\n\
        print_text(\"!\\n\");\n\
        print(\"hi\"[1]);\n\
        print(s[0]);\n\
    }\n";
    assert_eq!(out(ok), "hi!\n105\n104\n");
}
