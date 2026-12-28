//! End to end: compile to a real Windows executable, run it, check stdout and
//! the exit code. These are the tests that exercise the real target.
#![cfg(windows)]

mod common;

use common::run;

#[test]
fn arithmetic_edges_follow_the_documented_semantics() {
    let src = "fn main() uses io {\n\
        print(7 / 2);\n\
        print(-7 / 2);\n\
        print(7 % 3);\n\
        print(-7 % 3);\n\
        print(2 + 3 * 4);\n\
        print((2 + 3) * 4);\n\
        print(-9223372036854775808);\n\
        print(9223372036854775807 + 1);\n\
        print(-9223372036854775808 / -1);\n\
        print(-9223372036854775808 % -1);\n\
        print(10 - 3 - 2);\n\
        print(0);\n\
    }\n";
    let (out, code) = run(src);
    assert_eq!(code, 0);
    let want = [
        "3",
        "-3",
        "1",
        "-1",
        "14",
        "20",
        "-9223372036854775808",
        "-9223372036854775808",
        "-9223372036854775808",
        "0",
        "5",
        "0",
    ];
    assert_eq!(out, format!("{}\n", want.join("\n")));
}

#[test]
fn boolean_operators_short_circuit() {
    let src = "fn boom() -> bool uses io {\n    print(999);\n    return true;\n}\n\
        fn main() uses io {\n\
            if false && boom() { print(1); } else { print(2); }\n\
            if true || boom() { print(3); }\n\
            if true && boom() { print(4); }\n\
            if !false == true { print(5); }\n\
            let b: bool = 3 < 4;\n\
            if b != (5 <= 4) { print(6); }\n\
        }\n";
    let (out, code) = run(src);
    assert_eq!(code, 0);
    assert_eq!(out, "2\n3\n999\n4\n5\n6\n");
}

#[test]
fn calls_arguments_recursion_and_scopes() {
    let src = "fn sub3(a: i64, b: i64, c: i64) -> i64 { return a - b * c; }\n\
        fn f6(a: i64, b: i64, c: i64, d: i64, e: i64, g: i64) -> i64 {\n\
            return a + 2 * b + 3 * c + 4 * d + 5 * e + 6 * g;\n\
        }\n\
        fn fact(n: i64) -> i64 {\n    if n <= 1 { return 1; }\n    return n * fact(n - 1);\n}\n\
        fn main() uses io {\n\
            print(sub3(100, 7, 3));\n\
            print(f6(1, 2, 3, 4, 5, 6));\n\
            print(f6(sub3(10, 1, 1), f6(0, 0, 0, 0, 0, 1), 1, 1, 1, 1));\n\
            print(fact(20));\n\
            let x: i64 = 1;\n\
            let y = x + 1;\n\
            if true { let x: i64 = 50; print(x); }\n\
            print(x);\n\
            print(y);\n\
        }\n";
    let (out, code) = run(src);
    assert_eq!(code, 0);
    // f6(9, 6, 1, 1, 1, 1) = 9 + 12 + 3 + 4 + 5 + 6 = 39
    assert_eq!(out, "79\n91\n39\n2432902008176640000\n50\n1\n2\n");
}

#[test]
fn loops_and_mutation() {
    let src = "fn gcd(a: i64, b: i64) -> i64 {\n\
            let mut x: i64 = a;\n    let mut y: i64 = b;\n\
            while y != 0 {\n        let t: i64 = x % y;\n        x = y;\n        y = t;\n    }\n\
            return x;\n}\n\
        fn main() uses io {\n\
            let mut i: i64 = 1;\n    let mut sum: i64 = 0;\n\
            while i <= 100 { sum = sum + i; i = i + 1; }\n\
            print(sum);\n    print(gcd(48, 18));\n    print(gcd(17, 5));\n}\n";
    let (out, code) = run(src);
    assert_eq!(code, 0);
    assert_eq!(out, "5050\n6\n1\n");
}

#[test]
fn division_by_zero_traps_with_exit_code_101() {
    let src = "fn main() uses io {\n    let z: i64 = 0;\n    print(1);\n    print(5 / z);\n    print(2);\n}\n";
    let (out, code) = run(src);
    assert_eq!(out, "1\n");
    assert_eq!(code, 101);
    let (out, code) = run("fn main() uses io {\n    let z: i64 = 0;\n    print(5 % z);\n}\n");
    assert_eq!((out.as_str(), code), ("", 101));
}

#[test]
fn deep_recursion_fits_in_the_default_stack() {
    let src =
        "fn depth(n: i64) -> i64 {\n    if n == 0 { return 0; }\n    return 1 + depth(n - 1);\n}\n\
        fn main() uses io { print(depth(50000)); }\n";
    let (out, code) = run(src);
    assert_eq!((out.as_str(), code), ("50000\n", 0));
}

#[test]
fn the_sample_program_prints_fibonacci() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/samples/fib.gft"))
        .expect("sample");
    let (out, code) = run(&src);
    assert_eq!(code, 0);
    assert_eq!(out.lines().last(), Some("610"));
    assert_eq!(out.lines().count(), 16);
}

#[test]
fn long_but_allowed_expression_chains_compile_and_run() {
    // Left-deep trees recurse once per term in every pass; run on a big stack
    // like the CLI does.
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(|| {
            let sum = vec!["2"; 3000].join(" + ");
            run(&format!("fn main() uses io {{ print({sum}); }}\n"))
        })
        .expect("thread")
        .join()
        .expect("no crash");
    assert_eq!(out, ("6000\n".to_string(), 0));
}

#[test]
fn division_by_constants_matches_hardware_division_in_real_code() {
    const DIVISORS: [i64; 14] = [
        2,
        3,
        5,
        7,
        10,
        16,
        100,
        -3,
        -7,
        1_000_000_007,
        4_294_967_296,
        i64::MAX,
        -2_147_483_648,
        641,
    ];
    let mut body = String::new();
    for d in DIVISORS {
        body += &format!("acc = acc * 31 + x / ({d});\nacc = acc * 31 + x % ({d});\n");
    }
    let src = format!(
        "fn main() uses io {{\n\
         let mut x: i64 = 1;\nlet mut acc: i64 = 0;\nlet mut i: i64 = 0;\n\
         while i < 20000 {{\n\
         x = x * 6364136223846793005 + 1442695040888963407;\n{body}\
         i = i + 1;\n}}\nprint(acc);\nprint(x);\n}}\n"
    );
    let (mut x, mut acc) = (1i64, 0i64);
    for _ in 0..20000 {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        for d in DIVISORS {
            acc = acc.wrapping_mul(31).wrapping_add(x.wrapping_div(d));
            acc = acc.wrapping_mul(31).wrapping_add(x.wrapping_rem(d));
        }
    }
    let (out, code) = run(&src);
    assert_eq!(code, 0);
    assert_eq!(out, format!("{acc}\n{x}\n"));
}

#[test]
fn call_arguments_are_evaluated_left_to_right() {
    let src = "fn one() -> i64 uses io { print(1); return 100; }\n\
        fn two() -> i64 uses io { print(2); return 20; }\n\
        fn three() -> i64 uses io { print(3); return 3; }\n\
        fn sub3(x: i64, y: i64, z: i64) -> i64 { return x - y - z; }\n\
        fn main() uses io {\n\
            print(sub3(one(), two(), three()));\n\
            print(one() - two() - three());\n\
        }\n";
    let (out, code) = run(src);
    assert_eq!(code, 0);
    assert_eq!(out, "1\n2\n3\n77\n1\n2\n3\n77\n");
}

// ---- text, arrays and borrows ------------------------------------------

#[test]
fn text_output_decodes_escapes_and_does_not_add_a_newline() {
    let src = "fn main() uses io {\n\
        print_text(\"a\\tb\\\\c \\\"q\\\"\");\n\
        print_text(\"\\n\");\n\
        print_text(\"\");\n\
        print_text(\"ünï ✓\\n\");\n\
        print(len(\"ünï ✓\"));\n\
        print(byte_at(\"\\x41\\0\", 0));\n\
        print(byte_at(\"\\x41\\0\", 1));\n\
    }\n";
    let (out, code) = run(src);
    assert_eq!(code, 0);
    assert_eq!(out, "a\tb\\c \"q\"\nünï ✓\n9\n65\n0\n");
}

#[test]
fn the_sieve_and_the_sort_from_the_sample_run_correctly() {
    let src = std::fs::read_to_string("samples/arrays.gft").expect("sample");
    let (out, code) = run(&src);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "primes below 100: 25\nsorted:\n-1\n2\n3\n5\n7\n9\ngraft\n603\n"
    );
}

#[test]
fn text_travels_through_variables_parameters_and_results() {
    let src = "fn pick(first: bool) -> text {\n\
            if first { return \"one\\n\"; }\n\
            return \"two\\n\";\n\
        }\n\
        fn twice(t: text) uses io { print_text(t); print_text(t); }\n\
        fn main() uses io {\n\
            let a = pick(true);\n\
            let mut b = pick(false);\n\
            twice(a);\n\
            twice(b);\n\
            b = a;\n\
            print_text(b);\n\
            print(len(b));\n\
        }\n";
    let (out, code) = run(src);
    assert_eq!(code, 0);
    assert_eq!(out, "one\none\ntwo\ntwo\none\n4\n");
}

#[test]
fn arrays_are_filled_in_source_order_and_again_on_every_pass_of_a_loop() {
    let src = "fn tick() -> i64 uses io { print(7); return 1; }\n\
        fn main() uses io {\n\
            let first = [tick(), tick() + 1, 3];\n\
            print(first[0] * 100 + first[1] * 10 + first[2]);\n\
            let mut round = 0;\n\
            while round < 3 {\n\
                let mut cells = [0; 20];\n\
                cells[round] = round + 10;\n\
                print(cells[round] + cells[19] + cells[(round + 1) % 20]);\n\
                round = round + 1;\n\
            }\n\
        }\n";
    let (out, code) = run(src);
    assert_eq!(code, 0);
    assert_eq!(out, "7\n7\n123\n10\n11\n12\n");
}

#[test]
fn borrows_share_the_callers_array_and_can_be_passed_on() {
    let src = "fn bump(a: &mut [i64], by: i64) {\n\
            let mut i = 0;\n\
            while i < len(a) { a[i] = a[i] + by; i = i + 1; }\n\
        }\n\
        fn bump_twice(a: &mut [i64]) { bump(&mut a, 1); bump(&mut a, 10); }\n\
        fn total(a: &[i64]) -> i64 {\n\
            let mut sum = 0;\n\
            let mut i = 0;\n\
            while i < len(a) { sum = sum + a[i]; i = i + 1; }\n\
            return sum;\n\
        }\n\
        fn both(a: &[i64], b: &[i64]) -> i64 { return total(&a) * 1000 + total(&b); }\n\
        fn main() uses io {\n\
            let mut xs = [1, 2, 3];\n\
            let ys = [5; 4];\n\
            bump_twice(&mut xs);\n\
            print(xs[0] * 100 + xs[1] * 10 + xs[2] - 1000);\n\
            print(both(&xs, &ys));\n\
            print(both(&xs, &xs));\n\
        }\n";
    let (out, code) = run(src);
    assert_eq!(code, 0);
    // xs = [12, 13, 14]: 1200 + 130 + 14 - 1000 = 344; 39 * 1000 + 20; 39 * 1000 + 39
    assert_eq!(out, "344\n39020\n39039\n");
}

#[test]
fn every_way_to_leave_an_array_traps_with_exit_code_101_after_earlier_output() {
    let cases = [
        ("let a = [1, 2, 3]; print(a[3]);", "read past the end"),
        (
            "let a = [1, 2, 3]; print(a[0 - 1]);",
            "read a negative index",
        ),
        ("let mut a = [1, 2, 3]; a[3] = 9;", "store past the end"),
        (
            "let mut a = [1, 2, 3]; a[0 - 1] = 9;",
            "store a negative index",
        ),
        ("print(byte_at(\"abc\", 3));", "byte_at past the end"),
        ("print(byte_at(\"abc\", 0 - 1));", "byte_at negative"),
        (
            "let a = [1, 2]; print(first_of(&a, 2));",
            "read through a borrow",
        ),
        (
            "let mut a = [1, 2]; put(&mut a, 5, 1);",
            "store through a borrow",
        ),
        (
            "let mut a = [0; 40]; a[40] = 1;",
            "store past a filled array",
        ),
    ];
    for (body, what) in cases {
        let src = format!(
            "fn first_of(a: &[i64], i: i64) -> i64 {{ return a[i]; }}\n\
             fn put(a: &mut [i64], i: i64, v: i64) {{ a[i] = v; }}\n\
             fn main() uses io {{ print(1); {body} print(2); }}\n"
        );
        let (out, code) = run(&src);
        assert_eq!((out.as_str(), code), ("1\n", 101), "{what}");
    }
}

#[test]
fn an_assignment_evaluates_its_value_then_the_index_and_checks_it_last() {
    let src = "fn noisy(v: i64) -> i64 uses io { print(v); return v; }\n\
        fn main() uses io {\n\
            let mut a = [0, 0];\n\
            a[noisy(5)] = noisy(6);\n\
            print(99);\n\
        }\n";
    let (out, code) = run(src);
    assert_eq!((out.as_str(), code), ("6\n5\n", 101));
}

#[test]
fn big_frames_survive_because_the_stack_is_probed_page_by_page() {
    let lets: String = (0..16)
        .map(|i| format!("    let mut b{i} = [{i}; 4096];\n"))
        .collect();
    let src = format!(
        "fn heavy(depth: i64) -> i64 {{\n{lets}    b15[4095] = depth;\n    if depth > 0 {{ return heavy(depth - 1) + b0[0] + b15[4095]; }}\n    return b7[100] + b15[4095];\n}}\n\
         fn main() uses io {{\n    print(heavy(20));\n}}\n"
    );
    let (out, code) = run(&src);
    assert_eq!(code, 0);
    // depth 0 returns 7; each of 20 levels adds 0 + its own depth (1..=20)
    assert_eq!(out, format!("{}\n", 7 + (1..=20).sum::<i64>()));
}

#[test]
fn a_literal_of_the_longest_allowed_length_is_stored_whole() {
    let longest = graft::lexer::MAX_TEXT_BYTES;
    let text = "ab".repeat(longest / 2);
    let src = format!(
        "fn main() uses io {{\n    let t = \"{text}\";\n    print(len(t));\n    print(byte_at(t, {last}));\n    print_text(\"\\n\");\n}}\n",
        last = longest - 1
    );
    let (out, code) = run(&src);
    assert_eq!(code, 0);
    assert_eq!(out, format!("{longest}\n98\n\n"));
}
