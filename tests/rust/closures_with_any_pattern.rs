// Compare with rustc: closures with any pattern.
#![allow(unused)]
use std::collections::HashMap;
#[derive(Debug, Clone, PartialEq)]
struct Item { name: String, qty: u32, price: f64 }
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Pt { x: f64, y: f64 }
#[derive(Debug, Clone)]
enum Kind { A(i32), B { n: i32 }, C }
fn main() {
    let items = vec![Item { name: "a".into(), qty: 2, price: 1.5 }, Item { name: "b".into(), qty: 1, price: 4.0 }, Item { name: "c".into(), qty: 5, price: 0.5 }];
    let total: f64 = items.iter().map(|Item { qty, price, .. }| *qty as f64 * price).sum();
    println!("{total}");
    let names: Vec<&str> = items.iter().filter(|Item { qty, .. }| *qty > 1).map(|Item { name, .. }| name.as_str()).collect();
    println!("{:?}", names);
    let owned: Vec<(String, u32)> = items.clone().into_iter().map(|Item { name, qty, .. }| (name, qty)).collect();
    println!("{:?}", owned);
    let mut sorted = items.clone();
    sorted.sort_by(|Item { price: a, .. }, Item { price: b, .. }| b.partial_cmp(a).unwrap());
    println!("{:?}", sorted.iter().map(|i| i.price).collect::<Vec<_>>());
    let by: HashMap<String, f64> = items.iter().map(|Item { name, price, .. }| (name.clone(), *price)).collect();
    let mut keys: Vec<_> = by.iter().map(|(k, v)| (k.clone(), *v)).collect();
    keys.sort_by(|(a, _), (b, _)| a.cmp(b));
    println!("{:?}", keys);
    let pts = [Pt { x: 1.0, y: 2.0 }, Pt { x: 3.0, y: -1.0 }];
    println!("{:?}", pts.iter().map(|&Pt { x, y }| x * y).collect::<Vec<_>>());
    println!("{:?}", pts.iter().fold((0.0, 0.0), |(sx, sy), Pt { x, y }| (sx + x, sy + y)));
    println!("{:?}", pts.iter().zip(items.iter()).map(|(Pt { x, .. }, Item { qty, .. })| x + *qty as f64).collect::<Vec<_>>());
    println!("{:?}", pts.iter().enumerate().filter(|(i, Pt { x, .. })| *i > 0 && *x > 1.0).count());
    println!("{:?}", pts.iter().enumerate().map(|(i, &Pt { y, .. })| i as f64 * y).sum::<f64>());
    let kinds = [Kind::A(1), Kind::B { n: 2 }, Kind::C];
    println!("{:?}", kinds.iter().filter_map(|k| match k { Kind::A(n) | Kind::B { n } => Some(*n), Kind::C => None }).sum::<i32>());
    println!("{}", kinds.iter().filter(|k| matches!(k, Kind::A(n) | Kind::B { n } if *n > 1)).count());
    println!("{:?}", kinds.iter().filter_map(|k| if let Kind::A(n) | Kind::B { n } = k { Some(n * 10) } else { None }).collect::<Vec<_>>());
    let a_b = 7;
    println!("{:?}", [(1, 2, 3)].iter().map(|(a, b, ..)| a + b + a_b).collect::<Vec<_>>());
    println!("{:?}", [(1, 2, 3)].iter().map(|(a, b, ..)| format!("{a}{b}{a_b}")).collect::<Vec<_>>());
    let windows = [[1, 2], [3, 4]];
    println!("{:?}", windows.iter().map(|[a, b]| a * b).collect::<Vec<_>>());
    println!("{:?}", windows.iter().map(|&[a, b]| a * b).collect::<Vec<i32>>());
    println!("{:?}", windows.iter().map(|[a, ..]| *a).collect::<Vec<i32>>());
    println!("{:?}", windows.into_iter().map(|[a, b]| (b, a)).collect::<Vec<_>>());
    println!("{:?}", items.iter().map(|i @ Item { qty, .. }| i.price * *qty as f64).fold(0.0, f64::max));
    println!("{:?}", items.iter().min_by_key(|&Item { qty, .. }| qty).map(|Item { name, .. }| name));
    let nested = vec![((1, 'a'), Pt { x: 0.5, y: 1.0 })];
    println!("{:?}", nested.iter().map(|((n, c), Pt { y, .. })| format!("{n}{c}{y}")).collect::<Vec<_>>());
    let add = |(a, b): (i32, i32), Pt { x, .. }: Pt| a as f64 + b as f64 + x;
    println!("{}", add((1, 2), pts[0]));
    let show = |&(ref s, n): &(String, i32)| format!("{s}{n}");
    println!("{}", show(&("q".into(), 4)));
    let mut count = 0;
    items.iter().for_each(|Item { qty, .. }| count += qty);
    println!("{count}");
    println!("{:?}", items.iter().map(|Item { name, qty, .. }| { let up = name.to_uppercase(); format!("{up}{qty}") }).collect::<Vec<_>>().join(","));
}
