// Compare with rustc: methods that take patterns.
#![allow(unused)]
trait Visitor { fn visit(&mut self, kv: (&str, i32)) -> bool; fn both(&self, [a, b]: [i32; 2], _: bool) -> i32 { a - b } }
struct Sum { total: i32, seen: Vec<String> }
impl Visitor for Sum { fn visit(&mut self, (k, v): (&str, i32)) -> bool { self.total += v; self.seen.push(k.to_string()); v > 1 } }
struct Grid { rows: Vec<[u8; 3]> }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct At { r: usize, c: usize }
impl Grid {
    fn get(&self, At { r, c }: At) -> Option<u8> { self.rows.get(r)?.get(c).copied() }
    fn set(&mut self, At { r, c }: At, v: u8) { if let Some(row) = self.rows.get_mut(r) { if c < row.len() { row[c] = v; } } }
    fn near(&self, at @ At { r, c }: At) -> Vec<At> { [(r.wrapping_sub(1), c), (r + 1, c), (r, c + 1), (r, c.wrapping_sub(1))].into_iter().map(|(r, c)| At { r, c }).filter(|&p| p != at && self.get(p).is_some()).collect() }
}
fn apply<F>(f: F, (a, b): (i32, i32)) -> i32 where F: Fn((i32, i32)) -> i32 { f((a, b)) }
fn generic<T: std::fmt::Debug, U: Clone>((t, ref u): (T, U), [x, ..]: [i32; 3]) -> (String, U, i32) { (format!("{t:?}"), u.clone(), x) }
fn rec((a, b): (u64, u64)) -> u64 { if b == 0 { a } else { rec((b, a % b)) } }
fn main() {
    let mut s = Sum { total: 0, seen: vec![] };
    println!("{} {}", s.visit(("a", 1)), s.visit(("b", 5)));
    println!("{} {:?} {}", s.total, s.seen, s.both([9, 4], true));
    let mut g = Grid { rows: vec![[1, 2, 3], [4, 5, 6]] };
    g.set(At { r: 1, c: 2 }, 60);
    println!("{:?} {:?} {:?}", g.get(At { r: 1, c: 2 }), g.get(At { r: 2, c: 0 }), g.near(At { r: 0, c: 0 }));
    println!("{}", apply(|(a, b)| a * b, (6, 7)));
    println!("{:?}", generic(("t", vec![1]), [7, 8, 9]));
    println!("{}", rec((48, 36)));
}
