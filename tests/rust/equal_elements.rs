use std::cmp::Ordering;
use std::collections::{BTreeSet, BinaryHeap};
#[derive(Clone, Debug, PartialEq, Eq)]
struct Job { id: u64, rank: u64 }
impl Ord for Job { fn cmp(&self, o: &Self) -> Ordering { o.rank.cmp(&self.rank) } }
impl PartialOrd for Job { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
fn next(x: &mut u64) -> u64 { *x ^= *x << 13; *x ^= *x >> 7; *x ^= *x << 17; *x }
fn main() {
    let mut x: u64 = 88172645463325252;
    for n in [0, 1, 2, 3, 5, 8, 20, 100, 3000] {
        let all: Vec<Job> = (0..n).map(|id| Job { id, rank: next(&mut x) % (n / 3 + 1) }).collect();
        let mut h: BinaryHeap<Job> = all.iter().cloned().collect();
        let mut sum = 0;
        for i in 0..n * 2 {
            if next(&mut x) % 3 == 0 { h.push(Job { id: 10000 + i, rank: next(&mut x) % (n / 3 + 1) }); }
            else if let Some(j) = h.pop() { sum = (sum * 31 + j.id) % 1000000007; }
            if i == n { h.extend((0..n / 4).map(|k| Job { id: 20000 + k, rank: k % 3 })); }
            if i == n + 3 { h.extend((0..3).map(|k| Job { id: 30000 + k, rank: 1 })); }
        }
        let rest = h.clone().into_sorted_vec();
        for j in &rest { sum = (sum * 31 + j.id) % 1000000007; }
        println!("{n} {} {sum} {:?}", h.len(), h.peek().map(|j| j.id));
        let s: BTreeSet<Job> = all.into_iter().collect();
        println!("{:?}", s.iter().map(|j| j.id).take(9).collect::<Vec<_>>());
    }
    let mut best = vec![u64::MAX; 6];
    let edges = [(0, 1, 2), (0, 2, 2), (1, 3, 2), (2, 3, 2), (3, 4, 1), (1, 4, 3), (4, 5, 1)];
    let mut queue = BinaryHeap::new(); queue.push(Job { id: 0, rank: 0 }); best[0] = 0;
    while let Some(Job { id, rank }) = queue.pop() {
        if rank > best[id as usize] { continue; }
        print!("{id}:{rank} ");
        for &(a, b, d) in &edges { if a == id && rank + d < best[b as usize] { best[b as usize] = rank + d; queue.push(Job { id: b, rank: rank + d }); } }
    }
    println!("{:?}", best);
}
