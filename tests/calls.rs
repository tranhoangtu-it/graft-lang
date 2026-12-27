//! Calling convention: functions of one to four parameters take them in
//! registers, larger ones on the stack. Each program must print what the
//! reference interpreter says, on the system the tests run for.

mod common;

use common::{interp, project_from, run};

fn agree(src: &str) {
    let proj = project_from(src).unwrap_or_else(|d| panic!("{}\n{src}", d.to_human()));
    let diags = graft::check::check_project(&proj);
    assert!(diags.is_empty(), "{}\n{src}", diags[0].to_human());
    let want = interp::interpret(&proj.items).expect("quick to interpret");
    assert_eq!(run(src), want, "{src}");
}

/// Functions of every arity from one to six, called with arguments that need
/// the scratch registers (division, remainder, products, negation).
#[test]
fn every_arity_receives_its_arguments_in_order() {
    agree(
        "fn f1(a: i64) -> i64 { return a - 1; }\n\
         fn f2(a: i64, b: i64) -> i64 { return a * 10 + b; }\n\
         fn f3(a: i64, b: i64, c: i64) -> i64 { return a * 100 + b * 10 + c; }\n\
         fn f4(a: i64, b: i64, c: i64, d: i64) -> i64 { return a * 1000 + b * 100 + c * 10 + d; }\n\
         fn f5(a: i64, b: i64, c: i64, d: i64, e: i64) -> i64 { return f4(a, b, c, d) * 10 + e; }\n\
         fn f6(a: i64, b: i64, c: i64, d: i64, e: i64, f: i64) -> i64 { return f5(a, b, c, d, e) * 10 + f; }\n\
         fn main() uses io {\n\
             let x = 47;\n\
             let y = -9;\n\
             print(f1(x / 3));\n\
             print(f2(x / 3, y % 4));\n\
             print(f3(x % 5, y / 2, x * y));\n\
             print(f4(x / 3, y % 7, x - y, -x));\n\
             print(f5(1, 2, 3, 4, 5));\n\
             print(f6(x % 9, y % 9, x / 7, y / 7, 3, 1));\n\
         }\n",
    );
}

#[test]
fn calls_nested_in_arguments_do_not_clobber_earlier_ones() {
    agree(
        "fn id(a: i64) -> i64 { return a; }\n\
         fn f2(a: i64, b: i64) -> i64 { return a * 10 + b; }\n\
         fn f3(a: i64, b: i64, c: i64) -> i64 { return a * 100 + b * 10 + c; }\n\
         fn f4(a: i64, b: i64, c: i64, d: i64) -> i64 { return a * 1000 + b * 100 + c * 10 + d; }\n\
         fn main() uses io {\n\
             print(f2(id(1), 2));\n\
             print(f2(1, id(2)));\n\
             print(f2(id(1), id(2)));\n\
             print(f3(1, id(2), 3));\n\
             print(f3(id(1), 2, id(3)));\n\
             print(f4(id(1), 2, id(3), 4));\n\
             print(f4(1, id(2), 3, id(4)));\n\
             print(f2(7, 1 + id(2)));
             print(f3(7, 8, 1 + id(2) * 3));
             print(f2(f2(1, 2), f2(3, 4)));\n\
             print(f4(f2(1, 2), f3(3, 4, 5), f2(id(6), 7), f4(1, 2, 3, id(4))));\n\
         }\n",
    );
}

#[test]
fn parameters_survive_calls_whatever_their_home() {
    agree(
        "fn id(a: i64) -> i64 { return a; }\n\
         fn keep(a: i64, b: i64, c: i64) -> i64 {\n\
             let s = id(a);\n\
             let t = id(b);\n\
             let u = id(c);\n\
             return s * 100 + t * 10 + u + a + b + c;\n\
         }\n\
         fn busy(n: i64, a: i64, b: i64, c: i64) -> i64 {\n\
             let mut total = 0;\n\
             let mut i = 0;\n\
             while i < n {\n\
                 total = total + id(a) * i + b - c;\n\
                 i = i + 1;\n\
             }\n\
             return total + a + b + c;\n\
         }\n\
         fn main() uses io {\n\
             print(keep(1, 2, 3));\n\
             print(busy(50, 3, 5, 7));\n\
         }\n",
    );
}

#[test]
fn recursion_with_four_parameters() {
    agree(
        "fn sum4(n: i64, a: i64, b: i64, c: i64) -> i64 {\n\
             if n == 0 { return a * 100 + b * 10 + c; }\n\
             return sum4(n - 1, b, c, a + n);\n\
         }\n\
         fn main() uses io {\n\
             print(sum4(0, 1, 2, 3));\n\
             print(sum4(7, 1, 2, 3));\n\
             print(sum4(60, 4, 5, 6));\n\
         }\n",
    );
}

#[test]
fn a_trap_in_a_later_argument_stops_the_call() {
    let src = "fn f3(a: i64, b: i64, c: i64) -> i64 { return a + b + c; }\n\
               fn main() uses io {\n\
                   let z = 0;\n\
                   print(1);\n\
                   print(f3(1, 2, 5 / z));\n\
                   print(2);\n\
               }\n";
    agree(src);
    assert_eq!(run(src), ("1\n".to_string(), 101));
}

#[test]
fn arrays_text_and_borrows_travel_as_arguments() {
    agree(
        "fn dot(a: &[i64], b: &[i64], n: i64) -> i64 {\n\
             let mut s = 0;\n\
             let mut i = 0;\n\
             while i < n { s = s + a[i] * b[i]; i = i + 1; }\n\
             return s;\n\
         }\n\
         fn pick(t: text, i: i64, j: i64) -> i64 { return byte_at(t, i) * 1000 + byte_at(t, j); }\n\
         fn fill(a: &mut [i64], v: i64, w: i64) {\n\
             let mut i = 0;\n\
             while i < len(a) { a[i] = v + w * i; i = i + 1; }\n\
         }\n\
         fn main() uses io {\n\
             let mut x = [0; 6];\n\
             let mut y = [0; 6];\n\
             fill(&mut x, 1, 2);\n\
             fill(&mut y, 3, -1);\n\
             print(dot(&x, &y, len(x)));\n\
             print(pick(\"graft\", len(x) - 5, byte_at(\"abc\", 0) - 96));\n\
         }\n",
    );
}

#[test]
fn many_calls_in_one_expression_keep_every_partial_result() {
    agree(
        "fn g(a: i64, b: i64) -> i64 { return a * 3 + b; }\n\
         fn main() uses io {\n\
             let k = 5;\n\
             print(g(1, 2) + g(3, 4) * g(g(5, 6), g(7, 8)) - g(k, g(k, k)));\n\
             if g(k, 1) < g(k, 2) { print(1); } else { print(0); }\n\
             print(g(g(g(1, 1), 1), 1));\n\
         }\n",
    );
}
