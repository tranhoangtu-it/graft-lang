use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
struct P {
    a: i32,
}
fn total(n: i32) -> i32 {
    n * 2
}
fn main() {
    let a = Vec::<P>::new();
    let b = HashMap::<String, Vec<i32>>::new();
    let c = VecDeque::<u8>::with_capacity(10);
    let d = HashSet::<char>::default();
    let e = BTreeMap::<i32, i32>::new();
    println!(
        "{} {} {} {} {}",
        a.len(),
        b.len(),
        c.len(),
        d.len(),
        e.len()
    );
    let mut v = Vec::<P>::with_capacity(2);
    v.push(P { a: 3 });
    println!("{}", v[0].a);
    println!("{a} {b:?} {a}", a = v[0].a, b = "x");
    println!("{total} {}", total(3), total = 5);
    println!("{n}", n = total(4));
    println!("{x:>w$.p$}|{:<1$}|", 7, 3, x = 1.5, w = 6, p = 2);
    let s = format!("{who} is {age} years", who = "Bo", age = 7);
    println!("{s}");
    assert!(v.len() == 1, "{n} items", n = v.len());
    let w = 3;
    println!("{w} {}", w, w = 9);
}
