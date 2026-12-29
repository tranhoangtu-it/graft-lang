use std::collections::HashMap;
struct Seen; struct Tally { n: u32 }
impl Tally { fn add(&mut self, k: u32) -> u32 { self.n += k; self.n } }
fn fib(n: u64, memo: &mut HashMap<u64, u64>) -> u64 { if n < 2 { return n; } if let Some(&v) = memo.get(&n) { return v; } let r = fib(n - 1, memo) + fib(n - 2, memo); memo.insert(n, r); r }
fn fill(out: &mut Vec<i32>, n: i32) -> usize { for i in 0..n { out.push(i); } out.len() }
fn twice(t: &mut Tally) -> u32 { t.add(2); t.add(3) }
fn mark(_s: &mut Seen, x: i32) -> i32 { x + 1 }
fn text(s: &mut String) -> usize { s.push_str("abc"); s.len() }
fn main() {
    println!("{}", fib(80, &mut HashMap::new()));
    println!("{} {}", fill(&mut Vec::new(), 4), fill(&mut vec![1, 2], 3));
    println!("{} {}", twice(&mut Tally { n: 10 }), mark(&mut Seen, 4));
    println!("{}", text(&mut String::from("x")));
}
