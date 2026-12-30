// Compare with rustc: names with a capital letter in let.
#![allow(unused)]
#[derive(Debug, Clone, Copy, PartialEq)] enum C { Red, Green }
use C::*;
const LIMIT: i32 = 5;
fn f(t: (C, i32)) -> i32 { let (Red, x) = t else { return -1; }; x }
fn g(t: (i32, i32)) -> i32 { let (LIMIT, x) = t else { return -1; }; x }
fn h(c: C) -> bool { let Green = c else { return false; }; true }
fn k(n: i32) -> bool { let LIMIT = n else { return false; }; true }
fn list(v: &[i32]) -> i32 { let [LIMIT, x] = v else { return -1; }; *x }
fn m(t: (Option<i32>, i32)) -> i32 { let (None, x) = t else { return -1; }; x }
fn main() {
    println!("{} {} {} {}", f((Red, 1)), f((Green, 1)), g((5, 2)), g((4, 2)));
    println!("{} {} {} {} {} {}", h(Red), h(Green), k(5), k(6), m((None, 3)), m((Some(1), 3)));
    println!("{} {}", list(&[5, 9]), list(&[4, 9]));
    let (W, H) = (3, 4); println!("{}", W * H);
    for (c, n) in [(Red, 1), (Green, 2)] { if let (Red, n) = (c, n) { println!("red {n}"); } }
}
