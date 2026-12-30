use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeSet, BinaryHeap};
#[derive(Debug, Clone, Copy)]
struct Task { pri: u32, name: char }
impl PartialEq for Task { fn eq(&self, o: &Self) -> bool { self.pri == o.pri } }
impl Eq for Task {}
impl PartialOrd for Task { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Task { fn cmp(&self, o: &Self) -> Ordering { self.pri.cmp(&o.pri) } }
fn t(pri: u32, name: char) -> Task { Task { pri, name } }
fn main() {
    let v = vec![t(3, 'a'), t(1, 'b'), t(3, 'c'), t(1, 'd'), t(2, 'e'), t(3, 'f'), t(1, 'g')];
    println!("max {}", v.iter().max().unwrap().name);
    println!("min {}", v.iter().min().unwrap().name);
    println!("max_by {}", v.iter().max_by(|a, b| a.pri.cmp(&b.pri)).unwrap().name);
    println!("min_by {}", v.iter().min_by(|a, b| a.pri.cmp(&b.pri)).unwrap().name);
    println!("max_by_key {}", v.iter().max_by_key(|a| a.pri).unwrap().name);
    println!("min_by_key {}", v.iter().min_by_key(|a| a.pri).unwrap().name);
    println!("into max {}", v.clone().into_iter().max().unwrap().name);
    println!("into min {}", v.clone().into_iter().min().unwrap().name);
    println!("copied max {}", v.iter().copied().max().unwrap().name);
    println!("rev max {}", v.iter().rev().max().unwrap().name);
    println!("rev min {}", v.iter().rev().min().unwrap().name);
    println!("filter max {}", v.iter().filter(|x| x.pri < 3).max().unwrap().name);
    println!("cmp::max {}", std::cmp::max(v[0], v[2]).name);
    println!("cmp::min {}", std::cmp::min(v[0], v[2]).name);
    println!("a.max {} a.min {}", v[0].max(v[2]).name, v[0].min(v[2]).name);
    println!("opt {} {}", Some(v[0]).max(Some(v[2])).unwrap().name, Some(v[0]).min(Some(v[2])).unwrap().name);
    println!("tuple {} {}", (1, v[0]).max((1, v[2])).1.name, (1, v[0]).min((1, v[2])).1.name);
    println!("clamp {} {} {}", v[4].clamp(v[1], v[0]).name, t(0, 'x').clamp(v[1], v[0]).name, t(9, 'y').clamp(v[1], v[0]).name);
    println!("clamp eq {} {}", t(1, 'x').clamp(v[1], v[0]).name, t(3, 'y').clamp(v[1], v[0]).name);
    let mut lo = v[0];
    let mut hi = v[0];
    for x in &v {
        if *x < lo { lo = *x; }
        if *x >= hi { hi = *x; }
    }
    println!("minmax {} {}", lo.name, hi.name);
    let mut s = v.clone();
    s.sort();
    println!("sort {}", s.iter().map(|x| x.name).collect::<String>());
    let mut s = v.clone();
    s.sort_by(|a, b| b.cmp(a));
    println!("sort_by rev {}", s.iter().map(|x| x.name).collect::<String>());
    let mut s = v.clone();
    s.sort_by_key(|x| Reverse(x.pri));
    println!("sort_by_key rev {}", s.iter().map(|x| x.name).collect::<String>());
    let mut s = v.clone();
    s.sort_unstable();
    println!("sort_unstable {:?}", s.iter().map(|x| x.pri).collect::<Vec<_>>());
    let mut s = v.clone();
    s.sort();
    s.reverse();
    println!("sort reverse {}", s.iter().map(|x| x.name).collect::<String>());
    let mut d = v.clone();
    d.sort();
    d.dedup();
    println!("dedup {}", d.iter().map(|x| x.name).collect::<String>());
    let mut d = v.clone();
    d.sort();
    d.dedup_by_key(|x| x.pri);
    println!("dedup_by_key {}", d.iter().map(|x| x.name).collect::<String>());
    let mut d = v.clone();
    d.dedup_by(|a, b| a.pri + 2 == b.pri);
    println!("dedup_by {}", d.iter().map(|x| x.name).collect::<String>());
    let mut s = v.clone();
    s.sort();
    println!("contains {} position {:?}", s.contains(&t(2, 'z')), s.iter().position(|x| *x == t(3, 'z')));
    println!("rposition {:?}", s.iter().rposition(|x| *x == t(1, 'z')));
    let mut heap = BinaryHeap::new();
    for x in &v { heap.push(*x); }
    println!("heap peek {}", heap.peek().unwrap().pri);
    let mut out = Vec::new();
    while let Some(x) = heap.pop() { out.push(x.pri); }
    println!("heap {:?}", out);
    let mut heap = BinaryHeap::new();
    for x in &v { heap.push(Reverse(*x)); }
    let mut out = Vec::new();
    while let Some(Reverse(x)) = heap.pop() { out.push(x.pri); }
    println!("heap rev {:?}", out);
    let set: BTreeSet<Task> = v.iter().copied().collect();
    println!("set {}", set.iter().map(|x| x.name).collect::<String>());
    let f: [f64; 6] = [2.5, -1.0, 2.5, 7.25, -1.0, 7.25];
    println!("fmax {:?}", f.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    println!("fmin {:?}", f.iter().copied().fold(f64::INFINITY, f64::min));
    println!("partial max {:?}", f.iter().max_by(|a, b| a.partial_cmp(b).unwrap()));
    println!("partial min {:?}", f.iter().min_by(|a, b| a.partial_cmp(b).unwrap()));
    println!("total max {:?}", f.iter().copied().max_by(|a, b| a.total_cmp(b)));
    println!("total min {:?}", f.iter().copied().min_by(|a, b| a.total_cmp(b)));
    let z: [f64; 3] = [0.0, -0.0, 0.0];
    println!("zero {:?} {:?}", z.iter().max_by(|a, b| a.partial_cmp(b).unwrap()), z.iter().min_by(|a, b| a.partial_cmp(b).unwrap()));
    println!("fclamp {} {} {}", 5.5f64.clamp(1.0, 3.0), (-5.5f64).clamp(1.0, 3.0), 2.0f64.clamp(1.0, 3.0));
    println!("iclamp {} {} {}", 5.clamp(1, 3), (-5).clamp(1, 3), 2.clamp(1, 3));
    let words = ["bb", "a", "cc", "dd", "e"];
    println!("len max {} min {}", words.iter().max_by_key(|w| w.len()).unwrap(), words.iter().min_by_key(|w| w.len()).unwrap());
    println!("str max {} min {}", words.iter().max().unwrap(), words.iter().min().unwrap());
    let pairs = [(1, 'a'), (2, 'b'), (2, 'c'), (1, 'd')];
    println!("pairs {:?} {:?}", pairs.iter().max_by_key(|p| p.0), pairs.iter().min_by_key(|p| p.0));
    println!("pairs cmp {:?} {:?}", pairs.iter().max_by(|a, b| a.0.cmp(&b.0)), pairs.iter().min_by(|a, b| a.0.cmp(&b.0)));
}
