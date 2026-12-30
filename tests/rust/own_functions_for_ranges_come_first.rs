// A function of the program that takes an iterator is called for a range as well.
fn first(it: impl Iterator<Item = char>) -> String { it.take(2).collect() }
fn max(it: impl Iterator<Item = i32>) -> i32 { it.fold(0, |a, b| a.max(b)) + 100 }
fn sum(it: impl Iterator<Item = char>) -> u32 { it.map(|c| c as u32).sum() }
fn rev(it: impl Iterator<Item = i32>) -> Vec<i32> { let mut v: Vec<i32> = it.collect(); v.push(0); v.reverse(); v }
fn last(v: &[i32]) -> i32 { v[v.len() - 1] * 2 }
fn min(a: i32, b: i32) -> i32 { a - b }
fn count(v: &[i32]) -> usize { v.len() + 1 }
fn main() {
    println!("{:?} {} {} {:?}", first('x'..='z'), max(1..5), sum('x'..='z'), rev(1..3));
    println!("{} {} {}", max(vec![1, 2].into_iter()), first("hello".chars()), max([7, 8].iter().copied()));
    println!("{} {} {}", last(&[1, 2, 3]), min(5, 3), count(&[1]));
    println!("{} {}", (1..5).max().unwrap(), (1..5).sum::<i32>());
    println!("{} {}", 3.max(4), 3.min(4));
}
