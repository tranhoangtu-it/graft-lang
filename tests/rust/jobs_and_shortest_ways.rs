use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::cmp::{Ordering, Reverse};
#[derive(Debug, PartialEq, Eq)] struct Job { pri: u32, name: String }
impl Ord for Job { fn cmp(&self, o: &Self) -> Ordering { self.pri.cmp(&o.pri).then_with(|| o.name.cmp(&self.name)) } }
impl PartialOrd for Job { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] enum St { Idle, Run { left: u8 }, Done }
impl St { fn next(self) -> Self { match self { St::Idle => St::Run { left: 2 }, St::Run { left: 0 } => St::Done, St::Run { left } => St::Run { left: left - 1 }, d @ St::Done => d } } }
fn bfs(grid: &[&str], from: (usize, usize)) -> HashMap<(usize, usize), u32> {
    let mut seen = HashMap::new(); let mut q = VecDeque::from([(from, 0u32)]);
    while let Some(((r, c), d)) = q.pop_front() { if seen.contains_key(&(r, c)) { continue; } seen.insert((r, c), d); for (dr, dc) in [(0i32, 1i32), (1, 0), (0, -1), (-1, 0)] { let (nr, nc) = (r as i32 + dr, c as i32 + dc); if nr < 0 || nc < 0 || nr as usize >= grid.len() || nc as usize >= grid[0].len() { continue; } let p = (nr as usize, nc as usize); if grid[p.0].as_bytes()[p.1] == b'#' { continue; } q.push_back((p, d + 1)); } }
    seen
}
fn dijkstra(adj: &HashMap<char, Vec<(char, u32)>>, s: char) -> Vec<(char, u32)> { let mut dist: HashMap<char, u32> = HashMap::new(); let mut h = BinaryHeap::new(); h.push(Reverse((0, s))); while let Some(Reverse((d, u))) = h.pop() { if dist.get(&u).is_some_and(|&x| x <= d) { continue; } dist.insert(u, d); if let Some(es) = adj.get(&u) { for &(v, w) in es { h.push(Reverse((d + w, v))); } } } let mut v: Vec<_> = dist.into_iter().collect(); v.sort(); v }
fn main() {
    let mut h = BinaryHeap::new(); for (p, n) in [(2, "b"), (5, "x"), (2, "a")] { h.push(Job { pri: p, name: n.to_string() }); } println!("{:?}", h.peek().map(|j| &j.name)); while let Some(Job { name, pri }) = h.pop() { print!("{name}{pri} "); } println!();
    let mut s = St::Idle; let mut trail = vec![s]; while s != St::Done { s = s.next(); trail.push(s); } println!("{:?}", trail);
    let d = bfs(&["..#", ".#.", "..."], (0, 0)); let mut k: Vec<_> = d.iter().collect(); k.sort(); println!("{:?}", k);
    let mut adj: HashMap<char, Vec<(char, u32)>> = HashMap::new(); for (a, b, w) in [('a', 'b', 7), ('a', 'c', 3), ('c', 'b', 1), ('b', 'd', 2)] { adj.entry(a).or_default().push((b, w)); } println!("{:?}", dijkstra(&adj, 'a'));
    let mut win: VecDeque<i32> = VecDeque::with_capacity(3); let mut out = vec![]; for x in [1, 3, -1, 5] { if win.len() == 3 { win.pop_front(); } win.push_back(x); out.push(win.iter().sum::<i32>() as f32 / win.len() as f32); } println!("{:?}", out);
    let mut v = vec![3, 1, 2]; v.sort_by_key(|&x| Reverse(x)); println!("{:?} {:?}", v, v.binary_search_by(|p| 2.cmp(p))); let mut fs = vec![2.5, -1.0, 9.0]; fs.sort_by(|a, b| b.partial_cmp(a).unwrap()); println!("{:?}", fs);
}
