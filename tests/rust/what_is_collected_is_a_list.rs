use std::collections::BTreeSet;
use std::ops::Range;

fn numbers(from: i32) -> Range<i32> {
    from..from + 3
}

fn found() -> BTreeSet<i32> {
    [5, 1, 3].into_iter().collect()
}

fn list() -> Vec<i32> {
    vec![4, 2]
}

fn every_second(n: i32) -> impl Iterator<Item = i32> {
    (0..n).filter(|i| i % 2 == 0)
}

fn main() {
    let r = 1..4;
    println!("{:?}", r.clone().collect::<Vec<_>>());
    let v: Vec<i32> = r.clone().collect();
    let mut w = r.clone().collect::<Vec<i32>>();
    w.push(9);
    println!("{:?} {:?} {}", v, w, r.len());
    println!("{:?} {:?}", numbers(2).collect::<Vec<_>>(), numbers(5).rev().collect::<Vec<i32>>());
    println!("{:?} {:?}", found().into_iter().collect::<Vec<_>>(), found());
    println!("{:?}", list().into_iter().collect::<Vec<_>>());
    println!("{:?}", every_second(7).collect::<Vec<_>>());
}