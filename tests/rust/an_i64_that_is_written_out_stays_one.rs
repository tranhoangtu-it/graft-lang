use std::convert::TryInto;
const START: i64 = 5i64;
fn largest(v: &[i64]) -> i64 { let mut m = i64::MIN; for &x in v { m = m.max(x); } m }
fn main() {
    let s = "3000000000";
    println!("{}", s.parse().unwrap_or(0i64));
    println!("{}", s.parse().unwrap_or(-1i64));
    println!("{}", s.parse().unwrap_or(1isize));
    let mut total = 0i64;
    for t in ["1", "3000000000", "x"] { total += t.parse().unwrap_or(0); }
    println!("{total}");
    let mut sum = 0;
    for t in ["1", "3000000000", "x"] { sum += t.parse().unwrap_or(0); }
    println!("{sum}");
    let mut low = i64::MAX;
    for t in ["7", "3000000000", "x"] { low = low.min(t.parse().unwrap_or(9)); }
    println!("{low}");
    let v = [1i64, -5i64, 7];
    println!("{} {}", largest(&v), v.iter().map(|&n| n.try_into().unwrap_or(9u8)).max().unwrap());
    for i in 0..3i64 { print!("{i} "); }
    println!("{}", -9223372036854775808i64);
    match total { 0i64 => println!("zero"), _ => println!("{}", START) }
    let b = Box::<u8>::new(5); println!("{b}");
    let x = 300i64;
    let y: u8 = x.try_into().unwrap_or(1);
    println!("{y} {}", x / 7i64);
    let arr = [0i64; 3];
    println!("{arr:?} {}", 0xFFi64);
    let z = 10; let w: u64 = z; let q = s.parse().unwrap_or(z);
    println!("{w} {q}");
    let d = 10; println!("{}", s.parse().unwrap_or(d));
    let mut counts = std::collections::HashMap::new();
    for t in ["1", "1", "x"] { *counts.entry(t.parse().unwrap_or(0)).or_insert(0) += 1; }
    let mut keys: Vec<_> = counts.into_iter().collect(); keys.sort();
    println!("{keys:?}");
    let mut stack = Vec::new();
    for t in "3 4 + 5000000000 *".split(' ') { match t { "+" => { let b = stack.pop().unwrap(); let a = stack.pop().unwrap(); stack.push(a + b); } "*" => {} n => stack.push(n.parse::<i64>().unwrap()) } }
    println!("{stack:?}");
    let mut stack = vec![1];
    stack.push("5000000000".parse().unwrap_or(2));
    println!("{stack:?}");
    let best = ["5", "5000000000"].iter().map(|s| s.parse().unwrap_or(-1)).fold(0, |a, b| if b > a { b } else { a });
    println!("{best}");
    let (mut a, mut b) = (1, 2);
    a += "5000000000".parse().unwrap_or(3); b += "4".parse().unwrap_or(0);
    println!("{a} {b}");
}


