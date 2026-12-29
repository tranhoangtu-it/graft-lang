//! The release tier and tail calls: a program built with `--release` does the same as one
//! built without, stops at the same place, and has no calls where none are needed.

mod common;

use common::{project_from, run_tier};
use graft::link::Os;
use graft::{build, check, optimize};

/// The names of the functions of the program that are left in a release build.
fn left(src: &str) -> Vec<String> {
    let proj = project_from(src).expect("parses");
    let diags = check::check_project(&proj);
    assert!(diags.is_empty(), "{}", diags[0].to_human());
    let sigs = check::signatures(&proj.items);
    let items = optimize::program(&proj.items, "main");
    let code = build::compile_release(Os::host(), &items, &sigs, "main").expect("compiles");
    let program = code.program(vec!["test.gft".to_string()]);
    let names = program.functions.iter().map(|f| f.code.name.clone());
    let is_own = |name: &String| proj.items.iter().any(|i| i.val == *name);
    names.filter(is_own).collect()
}

/// Runs the program built both ways, requires the same result, and returns it.
fn same_both_ways(src: &str) -> (String, i32) {
    let plain = run_tier(src, false);
    let release = run_tier(src, true);
    assert_eq!(
        plain, release,
        "the release build behaves differently:\n{src}"
    );
    (plain.out, plain.code)
}

const SHOUT: &str = "fn shout(n: i64) -> i64 uses io {\n    print(n);\n    return n;\n}\n\n";

#[test]
fn constants_are_folded_and_identities_dropped() {
    let src = "fn main() uses io {\n\
        let x = 5 + 3;\n\
        print(60 * 60 * 24 + 1);\n\
        print(x * 1 + 0 - 0);\n\
        print(0 - 9223372036854775807 - 1);\n\
        print(7 / 2 + 7 % 2 + (0 - 7) / 2);\n\
        if (1 < 2) && (3 >= 3) {\n        print(5);\n    }\n\
    }\n";
    assert_eq!(
        same_both_ways(src),
        ("86401\n8\n-9223372036854775808\n1\n5\n".to_string(), 0)
    );
}

#[test]
fn folded_arithmetic_wraps_and_rounds_like_the_machine() {
    let src = "fn main() uses io {\n\
        let min = 0 - 9223372036854775807 - 1;\n\
        print(min / (0 - 1));\n\
        print(min % (0 - 1));\n\
        print((0 - 7) % 3);\n\
        print(7 % (0 - 3));\n\
        print((0 - 7) / 2);\n\
        print(9223372036854775807 + 1);\n\
        print(3037000500 * 3037000500);\n\
        print(0 - min);\n\
        let z = 1;\n\
        if z == 1 && false {\n        print(1);\n    } else {\n        print(2);\n    }\n\
        if z == 2 || true {\n        print(3);\n    }\n\
    }\n";
    assert_eq!(
        same_both_ways(src),
        (
            "-9223372036854775808\n0\n-1\n1\n-3\n-9223372036854775808\n-9223372036709301616\n-9223372036854775808\n2\n3\n"
                .to_string(),
            0
        )
    );
}

#[test]
fn a_division_that_traps_is_not_folded_away() {
    let src = "fn main() uses io {\n\
        print(1);\n\
        print(7 / 0);\n\
        print(2);\n\
    }\n";
    assert_eq!(same_both_ways(src), ("1\n".to_string(), 101));
    // Multiplying by zero only drops what cannot trap or print.
    let kept = "fn main() uses io {\n\
        let z = 0;\n\
        print(0 * (5 / z));\n\
    }\n";
    assert_eq!(same_both_ways(kept), (String::new(), 101));
    let kept_right = "fn main() uses io {\n\
        let z = 0;\n\
        print((5 / z) * 0);\n\
    }\n";
    assert_eq!(same_both_ways(kept_right), (String::new(), 101));
    let loud = format!(
        "{SHOUT}fn main() uses io {{\n    print(0 * shout(4));\n    print(shout(9) % 1);\n    print(shout(5) * 0);\n}}\n"
    );
    assert_eq!(same_both_ways(&loud), ("4\n0\n9\n0\n5\n0\n".to_string(), 0));
}

#[test]
fn comparisons_of_literals_fold_like_the_machine() {
    let mut body = String::new();
    let mut want = String::new();
    for (a, b) in [(2, 3), (3, 3), (4, 3)] {
        for op in ["==", "!=", "<", "<=", ">", ">="] {
            body += &format!("    if {a} {op} {b} {{\n        print(1);\n    }} else {{\n        print(0);\n    }}\n");
            let holds = match op {
                "==" => a == b,
                "!=" => a != b,
                "<" => a < b,
                "<=" => a <= b,
                ">" => a > b,
                _ => a >= b,
            };
            want += if holds { "1\n" } else { "0\n" };
        }
    }
    let src = format!("fn main() uses io {{\n{body}}}\n");
    assert_eq!(same_both_ways(&src), (want, 0));
}

#[test]
fn branches_that_cannot_run_disappear() {
    let src = "fn main() uses io {\n\
        if true {\n        print(1);\n    } else {\n        print(2);\n    }\n\
        if false {\n        print(3);\n    } else {\n        print(4);\n    }\n\
        if false {\n        print(5);\n    }\n\
        while false {\n        print(6);\n    }\n\
        if false {\n        print(7);\n    } else if true {\n        print(8);\n    } else {\n        print(9);\n    }\n\
    }\n";
    assert_eq!(same_both_ways(src), ("1\n4\n8\n".to_string(), 0));
}

#[test]
fn a_small_function_is_inlined_and_then_dropped() {
    let src = "fn square(x: i64) -> i64 {\n    return x * x;\n}\n\n\
        fn main() uses io {\n    let a = 6;\n    print(square(a) + square(3));\n}\n";
    assert_eq!(left(src), ["main"]);
    assert_eq!(same_both_ways(src), ("45\n".to_string(), 0));
}

#[test]
fn inlining_chains_through_the_callers() {
    let src = "fn inc(x: i64) -> i64 {\n    return x + 1;\n}\n\n\
        fn inc2(x: i64) -> i64 {\n    return inc(inc(x));\n}\n\n\
        fn inc4(x: i64) -> i64 {\n    return inc2(inc2(x));\n}\n\n\
        fn main() uses io {\n    let a = 10;\n    print(inc4(a));\n}\n";
    assert_eq!(left(src), ["main"]);
    assert_eq!(same_both_ways(src), ("14\n".to_string(), 0));
}

#[test]
fn calls_keep_their_order_when_a_function_is_inlined() {
    // `b - a` reads its parameters in the opposite order to the arguments.
    let two_calls = format!(
        "{SHOUT}fn back(a: i64, b: i64) -> i64 {{\n    return b - a;\n}}\n\n\
         fn main() uses io {{\n    print(back(shout(1), shout(2)));\n}}\n"
    );
    assert_eq!(same_both_ways(&two_calls), ("1\n2\n1\n".to_string(), 0));
    // A call that must happen before the body traps.
    let before_trap = format!(
        "{SHOUT}fn mix(a: i64, b: i64, c: i64) -> i64 {{\n    return a / b + c;\n}}\n\n\
         fn main() uses io {{\n    print(mix(1, 0, shout(7)));\n}}\n"
    );
    assert_eq!(same_both_ways(&before_trap), ("7\n".to_string(), 101));
    // A call and an argument that can trap: the trap must still come after the call.
    let reversed = format!(
        "{SHOUT}fn rplus(a: i64, b: i64) -> i64 {{\n    return b + a;\n}}\n\n\
         fn main() uses io {{\n    let z = 0;\n    print(rplus(shout(1), 5 / z));\n}}\n"
    );
    assert_eq!(same_both_ways(&reversed), ("1\n".to_string(), 101));
    // The call is used once and nothing else can interfere: it may be inlined.
    let alone = format!(
        "{SHOUT}fn plus(a: i64, b: i64) -> i64 {{\n    return a + b * 2;\n}}\n\n\
         fn main() uses io {{\n    print(plus(3, shout(5)));\n}}\n"
    );
    assert_eq!(same_both_ways(&alone), ("5\n13\n".to_string(), 0));
}

#[test]
fn an_argument_that_traps_or_prints_is_never_lost_or_skipped() {
    // Not read at all.
    let unused = "fn first(a: i64, b: i64) -> i64 {\n    return a;\n}\n\n\
        fn main() uses io {\n    let z = 0;\n    print(first(1, 5 / z));\n}\n";
    assert_eq!(same_both_ways(unused), (String::new(), 101));
    let unused_loud = format!(
        "{SHOUT}fn first(a: i64, b: i64) -> i64 {{\n    return a;\n}}\n\n\
         fn main() uses io {{\n    print(first(1, shout(2)));\n}}\n"
    );
    assert_eq!(same_both_ways(&unused_loud), ("2\n1\n".to_string(), 0));
    // Read only when `&&` gets that far.
    let skipped = "fn both(a: bool, b: bool) -> bool {\n    return a && b;\n}\n\n\
        fn main() uses io {\n    let z = 0;\n    if both(false, 1 / z == 0) {\n        print(1);\n    }\n}\n";
    assert_eq!(same_both_ways(skipped), (String::new(), 101));
    let skipped_loud = format!(
        "{SHOUT}fn either(a: bool, b: bool) -> bool {{\n    return a || b;\n}}\n\n\
         fn main() uses io {{\n    if either(true, shout(3) == 3) {{\n        print(1);\n    }}\n}}\n"
    );
    assert_eq!(same_both_ways(&skipped_loud), ("3\n1\n".to_string(), 0));
    // Read twice.
    let twice = format!(
        "{SHOUT}fn twice(a: i64) -> i64 {{\n    return a + a;\n}}\n\n\
         fn main() uses io {{\n    print(twice(shout(4)));\n}}\n"
    );
    assert_eq!(same_both_ways(&twice), ("4\n8\n".to_string(), 0));
}

#[test]
fn functions_main_never_reaches_are_dropped() {
    let src = "fn unused() -> i64 {\n    return 1;\n}\n\n\
        fn used(x: i64) -> i64 {\n    let y = x * 2;\n    return y;\n}\n\n\
        fn main() uses io {\n    print(used(4));\n}\n";
    assert!(!left(src).contains(&"unused".to_string()));
    assert_eq!(same_both_ways(src), ("8\n".to_string(), 0));
}

#[test]
fn a_tail_call_runs_in_constant_stack() {
    // Five million frames would not fit in the 64 MiB stack.
    let src = "fn count(n: i64, acc: i64) -> i64 {\n\
        if n == 0 {\n        return acc;\n    }\n\
        return count(n - 1, acc + 1);\n}\n\n\
        fn main() uses io {\n    print(count(5000000, 0));\n}\n";
    assert_eq!(same_both_ways(src), ("5000000\n".to_string(), 0));
}

#[test]
fn a_tail_call_hands_every_argument_the_old_parameters() {
    let gcd = "fn gcd(a: i64, b: i64) -> i64 {\n\
        if b == 0 {\n        return a;\n    }\n\
        return gcd(b, a % b);\n}\n\n\
        fn main() uses io {\n    print(gcd(1071, 462));\n    print(gcd(0, 9));\n}\n";
    assert_eq!(same_both_ways(gcd), ("21\n9\n".to_string(), 0));
    // Each round rotates the three values: a cycle that needs a spare place.
    let rotate = "fn rot(a: i64, b: i64, c: i64, n: i64) -> i64 {\n\
        if n == 0 {\n        return a * 100 + b * 10 + c;\n    }\n\
        return rot(b, c, a, n - 1);\n}\n\n\
        fn main() uses io {\n    print(rot(1, 2, 3, 4));\n    print(rot(1, 2, 3, 3));\n}\n";
    assert_eq!(same_both_ways(rotate), ("231\n123\n".to_string(), 0));
    // Five parameters travel on the stack.
    let five = "fn five(a: i64, b: i64, c: i64, d: i64, n: i64) -> i64 {\n\
        if n == 0 {\n        return a * 1000 + b * 100 + c * 10 + d;\n    }\n\
        return five(b, a + 1, d, c, n - 1);\n}\n\n\
        fn main() uses io {\n    print(five(1, 2, 3, 4, 5));\n}\n";
    // (1,2,3,4) -> (2,2,4,3) -> (2,3,3,4) -> (3,3,4,3) -> (3,4,3,4) -> (4,4,4,3)
    assert_eq!(same_both_ways(five), ("4443\n".to_string(), 0));
}

#[test]
fn the_calls_inside_the_arguments_of_a_tail_call_keep_their_order() {
    let src = format!(
        "{SHOUT}fn walk(n: i64, acc: i64) -> i64 uses io {{\n\
         if n == 0 {{\n        return acc;\n    }}\n\
         return walk(n - 1, shout(acc) + shout(n));\n}}\n\n\
         fn main() uses io {{\n    print(walk(2, 10));\n}}\n"
    );
    // acc=10, n=2: prints 10, 2 -> acc=12; prints 12, 1 -> acc=13; then n == 0.
    assert_eq!(same_both_ways(&src), ("10\n2\n12\n1\n13\n".to_string(), 0));
}

#[test]
fn a_tail_call_with_calls_in_two_arguments_evaluates_them_left_to_right() {
    // The second argument reads `n`, so `n` cannot be replaced first; the first
    // does not read `acc`, which tempts an order that runs the calls backwards.
    let src = format!(
        "{SHOUT}fn walk(n: i64, acc: i64) -> i64 uses io {{\n\
         if n == 0 {{\n        return acc;\n    }}\n\
         return walk(shout(n) - 1, shout(acc + n));\n}}\n\n\
         fn main() uses io {{\n    print(walk(2, 100));\n}}\n"
    );
    // n=2, acc=100: prints 2 then 102; n=1, acc=102: prints 1 then 103; then n=0.
    assert_eq!(
        same_both_ways(&src),
        ("2\n102\n1\n103\n103\n".to_string(), 0)
    );
}

#[test]
fn a_tail_call_that_passes_a_borrow_of_its_own_frame_stays_a_call() {
    // The callee reads the array its caller made; jumping would let the next round
    // build `local` over it, and the answer would be 0 instead of 1 + 2.
    let src = "fn deep(a: &[i64], n: i64) -> i64 {\n\
        let local = [n, n * 2];\n\
        if n == 0 {\n        return a[0] + a[1];\n    }\n\
        return deep(&local, n - 1);\n}\n\n\
        fn main() uses io {\n    let start = [7, 7];\n    print(deep(&start, 3));\n}\n";
    assert_eq!(same_both_ways(src), ("3\n".to_string(), 0));
}

#[test]
fn a_tail_call_that_hands_on_a_local_array_is_a_real_call() {
    // The array lives in this frame; jumping would let the next round overwrite it.
    let src = "fn first(a: &[i64]) -> i64 {\n    return a[0];\n}\n\n\
        fn dig(n: i64, seen: i64) -> i64 {\n\
        let local = [n, n * 2, n * 3];\n\
        if n == 0 {\n        return seen;\n    }\n\
        return dig(n - 1, seen * 10 + first(&local));\n}\n\n\
        fn pass(a: &mut [i64], n: i64) -> i64 {\n\
        if n == 0 {\n        return a[0];\n    }\n\
        a[0] = a[0] + n;\n\
        return pass(a, n - 1);\n}\n\n\
        fn main() uses io {\n    let mut buf = [1, 2, 3];\n    print(dig(3, 0));\n    print(pass(&mut buf, 100000));\n}\n";
    assert_eq!(same_both_ways(src), ("321\n5000050001\n".to_string(), 0));
}

#[test]
fn the_release_flag_drops_functions_in_the_built_program() {
    use std::process::Command;
    let dir = std::env::temp_dir().join(format!("graft-optimize-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let source = dir.join("p.gft");
    std::fs::write(
        &source,
        "fn twice(x: i64) -> i64 {\n    return x + x;\n}\n\nfn main() uses io {\n    let a = 4;\n    print(twice(a));\n}\n",
    )
    .expect("write source");
    let functions = |release: bool| -> usize {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_graft"));
        cmd.arg("build")
            .arg("--json")
            .arg(&source)
            .arg("-o")
            .arg(dir.join("p.out"));
        if release {
            cmd.arg("--release");
        }
        let out = cmd.output().expect("run graft");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let after = text
            .split("\"functions\":")
            .nth(1)
            .expect("functions field");
        after
            .trim_end_matches(&['}', '\n', '\r'][..])
            .parse()
            .expect("a count")
    };
    assert_eq!((functions(false), functions(true)), (2, 1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_taken_out_of_a_loop_still_happens_only_if_the_loop_runs() {
    let src = "fn sum(v: &[i64], n: i64, z: i64) -> i64 uses io {\n\
            let mut s = 0;\n\
            for i in 0..n {\n\
                s += 100 / z + v[7];\n\
                print(i);\n\
            }\n\
            s\n\
        }\n\n\
        fn main() uses io {\n\
            let none = len(args());\n\
            let v = [1, 2, 3];\n\
            print(sum(v, none, none));\n\
            print(sum([0, 1, 2, 3, 4, 5, 6, 7], 2, 4));\n\
            print(sum(v, 2, none));\n\
        }\n";
    let (out, code) = same_both_ways(src);
    assert_eq!((out.as_str(), code), ("0\n0\n1\n64\n", 101));
    // The error comes after what the first round prints.
    let late = src.replace(
        "s += 100 / z + v[7];\nprint(i);",
        "print(i);\ns += v[7] + 100 / z;",
    );
    assert_eq!(same_both_ways(&late).0, "0\n0\n1\n64\n0\n");
}

#[test]
fn numbers_that_go_around_are_not_taken_for_positive_ones() {
    let src = "fn main() uses io {\n\
            let n = len(args());\n\
            let mut i = 9223372036854775805 + n;\n\
            let mut s = 0;\n\
            while i > 0 { s += i % 7 + i / 2; i += 1; }\n\
            print(s, i, i / 3, i % 5);\n\
            for j in 9223372036854775804 + n..9223372036854775807 { print(j % 10, (j + 9) / 8, (j + 9) % 10); }\n\
            let mut k = 3;\n\
            while k > -4 { print(k / 2, k % 2, k / 7, k & 1); k -= 1; }\n\
        }\n";
    // What the same program in Rust prints.
    let want = "-4611686018427387897 -9223372036854775808 -3074457345618258602 -3\n4 -1152921504606846975 -3\n5 -1152921504606846975 -2\n6 -1152921504606846975 -1\n1 1 0 1\n1 0 0 0\n0 1 0 1\n0 0 0 0\n0 -1 0 1\n-1 0 0 0\n-1 -1 0 1\n";
    assert_eq!(same_both_ways(src), (want.to_string(), 0));
}

#[test]
fn an_index_that_can_be_out_of_range_is_checked_in_a_loop_of_known_ends() {
    for (head, index, last) in [
        ("for i in 0..len(v)", "i", None),
        ("for i in 0..=len(v)", "i", Some(4)),
        ("for i in 1..len(v)", "i - 1", None),
        ("for i in 0..len(v)", "i - 1", Some(-1)),
        ("for i in 0..len(v) - 1", "i + 1", None),
        ("for i in 0..len(v)", "i + 1", Some(4)),
    ] {
        let src = format!(
            "fn main() uses io {{\n\
                let mut v: vec<i64> = [];\n\
                for i in 0..4 + len(args()) {{ v.push(i * i); }}\n\
                let mut s = 0;\n\
                {head} {{ s += v[{index}]; }}\n\
                print(s);\n\
            }}\n"
        );
        let ran = run_tier(&src, true);
        assert_eq!(ran, run_tier(&src, false), "{src}");
        match last {
            None => assert_eq!(ran.code, 0, "{src}"),
            Some(i) => assert!(
                ran.err
                    .starts_with(&format!("error: index {i} is out of range for length 4\n")),
                "{src}{}",
                ran.err
            ),
        }
    }
}

#[test]
fn more_values_than_registers_survive_calls() {
    let mut body = String::new();
    for i in 0..18 {
        body += &format!("let mut a{i} = n + {i};\nlet mut f{i} = to_f64(n) + {i}.5;\n");
    }
    body += "for i in 0..5 {\n";
    for i in 0..18 {
        let j = (i + 7) % 18;
        body += &format!("a{i} += a{j} * i - deep(3);\nf{i} = f{i} * 0.5 + f{j};\n");
    }
    body += "}\n";
    for i in 0..18 {
        body += &format!("print(a{i}, f{i});\n");
    }
    let src = format!(
        "fn deep(n: i64) -> i64 {{ if n == 0 {{ 1 }} else {{ deep(n - 1) + deep(n - 1) }} }}\n\n\
         fn main() uses io {{\nlet n = len(args());\n{body}}}\n"
    );
    let (out, code) = same_both_ways(&src);
    assert_eq!((out.lines().count(), code), (18, 0));
}

#[test]
fn functions_that_are_handed_over_become_part_of_the_code() {
    let src = "struct Point { x: i64, y: i64 }\n\n\
        fn norm(p: &Point) -> i64 { p.x * p.x + p.y * p.y }\n\n\
        fn main() uses io {\n\
            let mut points: vec<Point> = [];\n\
            for i in 0..20 { points.push(Point { x: i * 7 % 11, y: i * 5 % 13 }); }\n\
            let least = len(args()) + 40;\n\
            points.sort_by(|a, b| norm(a) < norm(b));\n\
            let far = points.filter(|p| norm(p) > least).map(|p| p.x - p.y);\n\
            print(far, far.fold(0, |a, b| a * 3 + b));\n\
        }\n";
    assert_eq!(left(src), ["main"]);
    let (out, code) = same_both_ways(src);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_short_loop_that_is_written_out_keeps_its_jumps() {
    let src = "fn main() uses io {\n\
            let n = len(args());\n\
            for i in 0..4 {\n\
                if i == n + 1 { continue; }\n\
                if i == n + 3 { break; }\n\
                print(i);\n\
            }\n\
            let mut k = 0;\n\
            while k < 6 { k += 2; if k == 4 { continue; } print(k); }\n\
            for a in 0..3 { for b in 0..2 { if a == b + n { continue; } print(a * 10 + b); } }\n\
        }\n";
    let want = "0\n2\n2\n6\n1\n10\n20\n21\n";
    assert_eq!(same_both_ways(src), (want.to_string(), 0));
}

#[test]
fn both_builds_name_the_place_of_an_error_deep_in_other_functions() {
    let src = "fn at(v: &[i64], i: i64) -> i64 {\n    v[i]\n}\n\n\
        fn twice(v: &[i64], i: i64) -> i64 {\n    at(v, i) + at(v, i + 1)\n}\n\n\
        fn main() uses io {\n    let v = [1, 2, 3];\n    print(twice(v, 0));\n    print(twice(v, 2));\n}\n";
    for release in [false, true] {
        let ran = run_tier(src, release);
        let place = "error: index 3 is out of range for length 3\n  at test.gft:2 in at\n";
        assert_eq!((ran.out.as_str(), ran.err.as_str()), ("3\n", place));
    }
}

/// What is known about a quotient of numbers of both signs decides whether an index is checked.
#[test]
fn an_index_from_a_division_is_checked_where_it_can_be_too_large() {
    let program = |least: i64, most: i64, x: i64, y: i64, plus: i64| {
        format!(
            "fn pick(x: i64, y: i64) -> i64 {{\n\
                let v = [1, 2, 3, 4, 5, 6, 7, 8];\n\
                if x >= {least} && x <= {most} && y >= 1 && y <= 10 {{\n        return v[x / y + {plus}];\n    }}\n\
                0\n}}\n\n\
            fn main() uses io {{\n    let n = args().len();\n    print(pick({x} + n, {y} - n));\n}}\n"
        )
    };
    for (least, most, x, y, plus) in [
        (-10, -5, -5, 10, 10),
        (-10, -5, -10, 1, 10),
        (-10, 5, 5, 1, 4),
        (-10, 5, -10, 1, 5),
        (5, 10, 10, 1, 0),
        (5, 10, 5, 10, 0),
    ] {
        let index = x / y + plus;
        let (out, code) = same_both_ways(&program(least, most, x, y, plus));
        match (0..8).contains(&index) {
            true => assert_eq!((out, code), (format!("{}\n", index + 1), 0)),
            false => assert_eq!(code, 101, "{x} / {y} + {plus}"),
        }
    }
}

/// What a round prints comes before the error of a check behind it, although the check is the
/// same in every round.
#[test]
fn what_a_round_does_first_is_seen_before_its_check_fails() {
    let src = "fn show(v: &vec<i64>, at: i64, rounds: i64) uses io {\n\
        for i in 0..rounds {\n        print(i);\n        print(v[at]);\n    }\n\
    }\n\n\
    fn main() uses io {\n    let mut v = [];\n    for i in 0..4 { v.push(i * i); }\n\
        let at = args().len() + 3;\n    show(&v, at, 2);\n    show(&v, at + 1, 0);\n    show(&v, at + 1, 2);\n}\n";
    assert_eq!(same_both_ways(src), ("0\n9\n1\n9\n0\n".to_string(), 101));
    // Of two checks that fail in the first round the first one speaks, also when the second
    // one is the same in every round and could stand before the loop.
    let two =
        "fn main() uses io {\n    let mut v: vec<i64> = [];\n    for i in 0..3 { v.push(i); }\n\
        let far = args().len() + 9;\n    let mut total = 0;\n    let mut i = 5;\n\
        loop {\n        total += v[i];\n        total += v[far];\n        i += 1;\n\
            if i > 7 {\n            break;\n        }\n    }\n    print(total);\n}\n";
    for release in [false, true] {
        let first = "error: index 5 is out of range for length 3\n";
        let ran = run_tier(two, release);
        assert!(ran.err.starts_with(first), "{release}: {}", ran.err);
    }
}

/// `i <= len(v)` is no reason to leave out the check of `v[i]`, and neither is a condition
/// about a number beside it.
#[test]
fn a_condition_that_allows_the_length_itself_keeps_the_check() {
    for cond in [
        "i <= len(v)",
        "len(v) >= i",
        "i - 1 < len(v)",
        "i < len(v) + 1",
        "i + 1 <= len(v) + 1",
    ] {
        let src = format!(
            "fn pick(v: &vec<i64>, i: i64) -> i64 {{\n    if i >= 0 && {cond} {{\n        return v[i];\n    }}\n    -1\n}}\n\n\
            fn main() uses io {{\n    let mut v = [];\n    for i in 0..5 {{ v.push(i * 7); }}\n\
                let n = args().len();\n    print(pick(&v, 4 + n), pick(&v, 9 + n));\n    print(pick(&v, 5 + n));\n}}\n"
        );
        assert_eq!(same_both_ways(&src), ("28 -1\n".to_string(), 101), "{cond}");
    }
    // The same where the list and its length are at hand.
    let here = "fn main() uses io {\n    let mut v: vec<i64> = [];\n    for i in 0..5 { v.push(i * 7); }\n\
        let at = args().len() + 5;\n    if at <= len(v) {\n        print(v[at]);\n    }\n    print(0);\n}\n";
    assert_eq!(same_both_ways(here), (String::new(), 101));
}
