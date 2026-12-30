// Compare with rustc: patterns and names around them.
#![allow(unused)]
#[derive(Debug, Clone)]
struct A { x: i32, y: i32, s: String }
fn main() {
    let x = 10; let x_y = 100;
    let a = A { x: 1, y: 2, s: "s".into() };
    let f = |A { x, y, .. }: &A| x + y + x_y;
    println!("{} {x}", f(&a));
    let g = |&(x, _, ..): &(i32, i32, i32)| { let y = x + 1; x * y };
    println!("{} {x}", g(&(3, 4, 5)));
    for A { x, s, .. } in vec![a.clone(), A { x: 5, ..a.clone() }] { let x = x * 2; println!("{x}{s}"); }
    println!("{x}");
    let each = "each"; let whole = "whole"; let parts = "parts";
    for A { y, .. } in [&a] { println!("{y} {each} {whole} {parts}"); }
    match (x, x_y) { (x, ..) if x > 50 => println!("big"), (.., x) => println!("last {x}") }
    let A { x: y, y: x, .. } = a.clone();
    println!("{x}{y}");
    let v: Vec<A> = vec![a.clone()];
    let r: Vec<String> = v.iter().flat_map(|A { s, x, .. }| (0..*x + 1).map(move |i| format!("{s}{i}"))).collect();
    println!("{r:?}");
    let total: i32 = v.iter().map(|A { x, y, .. }| { let t = |A { x: k, .. }: &A| k + x; t(&v[0]) + y }).sum();
    println!("{total}");
    let n = 'out: loop { for A { x, .. } in &v { if *x == 1 { break 'out *x; } } break 0; };
    println!("{n}");
    let mut it = v.iter().map(|A { x, y, .. }| (x, y));
    if let Some((x, y)) = it.next() { println!("{}", x - y); }
    let early = |A { x, .. }: A| -> i32 { if x == 1 { return -1; } x };
    println!("{} {}", early(a.clone()), early(A { x: 7, ..a }));
}
