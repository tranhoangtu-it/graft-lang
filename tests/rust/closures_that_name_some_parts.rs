// Compare with rustc: closures that name some parts.
#![allow(unused)]
use std::cmp::Reverse;
fn main() {
    let mut stats = vec![(3, "c", 1.5), (1, "a", 0.5), (2, "b", 2.5)];
    stats.sort_by_key(|&(p, ..)| Reverse(p));
    println!("{:?}", stats);
    stats.sort_by_key(|(id, ..)| *id);
    println!("{:?}", stats);
    let names: Vec<_> = stats.iter().map(|(_, name, ..)| name.to_uppercase()).collect();
    println!("{:?}", names);
    println!("{}", stats.iter().any(|(s, ..)| *s == 2));
    println!("{:?}", stats.iter().map(|(.., w)| w).sum::<f64>());
    println!("{:?}", stats.iter().map(|&(a, .., w)| a as f64 * w).fold(0.0, |a, b| a + b));
    println!("{:?}", stats.iter().find(|(n, ..)| *n == 3));
    println!("{:?}", stats.iter().position(|(.., w)| *w > 2.0));
    println!("{:?}", stats.iter().filter(|(_, s, ..)| *s != "a").count());
    println!("{:?}", stats.iter().max_by_key(|(_, s, ..)| s.len()));
    println!("{:?}", stats.iter().enumerate().map(|(i, (id, ..))| i as i32 * id).collect::<Vec<_>>());
    let owned: Vec<(String, i32, i32)> = vec![("x".into(), 1, 2), ("y".into(), 3, 4)];
    let s: Vec<String> = owned.into_iter().map(|(n, ..)| n).collect();
    println!("{:?}", s);
    let all = [(1, 2, 3), (4, 5, 6)];
    println!("{:?}", all.iter().fold(0, |sum, (a, .., c)| sum + a * c));
    println!("{:?}", all.iter().partition::<Vec<(i32, i32, i32)>, _>(|(a, ..)| *a > 1));
    println!("{:?}", all.iter().min_by(|(a, ..), (b, ..)| b.cmp(a)));
}
