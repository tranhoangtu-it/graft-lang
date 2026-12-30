// Compare with rustc: loops with any pattern.
#![allow(unused)]
use std::collections::{BTreeMap, HashMap};
use std::cmp::Reverse;
struct TestCase { input: &'static str, expected: i32 }
#[derive(Debug, Clone, Copy)]
struct P { x: i32, y: i32 }
struct S(f64, [i32; 2]);
fn main() {
    let cases = [TestCase { input: "a", expected: 1 }, TestCase { input: "bb", expected: 2 }];
    for (i, TestCase { input, expected }) in cases.iter().enumerate() { println!("{i} {input} {expected} {}", input.len() as i32 == *expected); }
    let all = vec![("a".to_string(), 1), ("b".to_string(), 2)];
    for &(ref name, n) in &all { println!("{name} {n}"); }
    for (name, n) in all.iter() { println!("{name} {n}"); }
    let ps = [P { x: 1, y: 2 }, P { x: 3, y: 4 }];
    for &P { x, y } in &ps { println!("{}", x * y); }
    for P { x, .. } in ps { println!("{x}"); }
    for (P { x, .. }, P { y, .. }) in ps.iter().zip(ps.iter().skip(1)) { println!("{x}{y}"); }
    let mut m: BTreeMap<i32, P> = BTreeMap::new();
    for (i, p) in ps.iter().enumerate() { m.insert(i as i32, *p); }
    for (k, P { x, y }) in &m { println!("{k}: {x} {y}"); }
    for (k, &P { x, y }) in m.iter() { println!("{k}: {x} {y}"); }
    for (_, P { x, .. }) in m.iter_mut() { *x += 10; }
    println!("{:?}", m);
    for (k, P { x, y }) in m { println!("{k}: {x} {y}"); }
    let levels = vec![(Reverse(3), 'c'), (Reverse(1), 'a')];
    for (Reverse(l), c) in &levels { println!("{l}{c}"); }
    for (Reverse(l), c) in levels { println!("{l}{c}"); }
    let path = vec![(0.5, S(1.0, [1, 2])), (1.5, S(2.0, [3, 4]))];
    for (t, S(w, [a, b])) in path.iter().take(6) { println!("{t} {w} {a} {b}"); }
    for [a, b] in [[1, 2], [3, 4]] { println!("{a}{b}"); }
    for &[a, b] in &[[1, 2], [3, 4]] { println!("{a}{b}"); }
    for (a, [b, c]) in [(1, [2, 3])] { println!("{a}{b}{c}"); }
    let each = 100;
    for P { x, y } in &ps { println!("{}", x + y + each); }
    for (i, (a, .., c)) in [(1, 2, 3), (4, 5, 6)].into_iter().enumerate() { println!("{i}{a}{c}"); }
    for (mut a, b) in [(1, 2)] { a += b; println!("{a}"); }
    for w in ps.windows(2) { if let [P { x: a, .. }, P { x: b, .. }] = w { println!("{a} {b}"); } }
    let h: HashMap<&str, (i32, i32)> = [("k", (1, 2))].into_iter().collect();
    for (k, (a, b)) in &h { println!("{k}{a}{b}"); }
    for (k, &(a, b)) in &h { println!("{k}{a}{b}"); }
}
