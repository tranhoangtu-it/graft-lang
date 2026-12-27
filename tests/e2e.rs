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
