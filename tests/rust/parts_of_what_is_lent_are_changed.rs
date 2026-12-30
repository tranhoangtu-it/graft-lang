// Compare with rustc: parts of what is lent are changed.
#![allow(unused)]
#[derive(Debug, Clone, Default)]
struct Acc { name: String, bal: i64, log: Vec<i64>, inner: Inner }
#[derive(Debug, Clone, Default)]
struct Inner { a: i32, b: Vec<String> }
#[derive(Debug)]
struct Pair(i32, Vec<i32>);
fn add(Acc { bal, log, .. }: &mut Acc, n: i64) { *bal += n; log.push(*bal); }
fn deep(Acc { inner: Inner { a, b }, name, .. }: &mut Acc) { *a += 1; b.push(name.clone()); name.push('!'); }
fn swap_in(Pair(n, list): &mut Pair) { std::mem::swap(n, &mut list[0]); list.sort(); }
fn tuple((a, b): &mut (i32, String)) { *a *= 2; b.push('x'); }
fn both((a, b): (&mut i32, &mut i32)) { std::mem::swap(a, b); }
fn main() {
    let mut a = Acc::default();
    add(&mut a, 5); add(&mut a, 7); deep(&mut a);
    println!("{:?}", a);
    let mut p = Pair(1, vec![9, 5, 7]);
    swap_in(&mut p);
    println!("{:?}", p);
    let mut t = (4, "t".to_string());
    tuple(&mut t);
    println!("{:?}", t);
    let (mut x, mut y) = (1, 2);
    both((&mut x, &mut y));
    println!("{x} {y}");
    let Acc { bal, log, .. } = &mut a;
    *bal = 100; log.clear(); log.push(*bal + 1);
    println!("{:?}", a);
    let Acc { inner: Inner { a: n, b }, name, .. } = &mut a;
    *n += 5; b.push("z".into()); name.clear();
    println!("{:?}", a);
    let Pair(n, l) = &mut p;
    *n += 1; l.push(*n);
    println!("{:?}", p);
    let f = |Pair(n, l): &mut Pair| { *n += 1; l.push(*n); };
    f(&mut p);
    println!("{:?}", p);
    let mut all = vec![Pair(1, vec![]), Pair(2, vec![])];
    all.iter_mut().for_each(|Pair(n, l)| { *n *= 10; l.push(*n); });
    for Pair(n, l) in all.iter_mut() { *n += 1; l.push(*n); }
    for Pair(n, l) in &mut all { *n += 1; l.push(*n); }
    for (i, Pair(n, l)) in all.iter_mut().enumerate() { *n += i as i32; l.push(*n); }
    println!("{:?}", all);
    let mut ts = vec![(1, 2, 3), (4, 5, 6)];
    for (a, .., c) in ts.iter_mut() { *a += *c; *c = 0; }
    for (_, b, ..) in &mut ts { *b = 9; }
    println!("{:?}", ts);
    ts.iter_mut().for_each(|(a, ..)| *a = 1);
    println!("{:?}", ts);
}
