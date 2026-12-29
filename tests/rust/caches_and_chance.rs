use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;
use std::hash::Hash;
#[derive(Debug, Clone, PartialEq)] enum Ev<K> { Hit(K), Miss(K), Evict { key: K, age: u64 } }
struct Cache<K, V, F> where F: Fn(&K) -> V { cap: usize, make: F, map: HashMap<K, (V, u64)>, tick: u64, log: Vec<Ev<K>> }
impl<K: Eq + Hash + Clone + Debug + Ord, V: Clone, F: Fn(&K) -> V> Cache<K, V, F> {
    fn new(cap: usize, make: F) -> Self { Self { cap, make, map: HashMap::with_capacity(cap), tick: 0, log: Vec::new() } }
    fn get(&mut self, k: K) -> V { self.tick += 1; if let Some((v, t)) = self.map.get_mut(&k) { *t = self.tick; self.log.push(Ev::Hit(k)); return v.clone(); } if self.map.len() == self.cap { let (old, age) = self.map.iter().map(|(k, (_, t))| (k.clone(), *t)).min_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0))).expect("not empty"); self.map.remove(&old); self.log.push(Ev::Evict { key: old, age: self.tick - age }); } let v = (self.make)(&k); self.map.insert(k.clone(), (v.clone(), self.tick)); self.log.push(Ev::Miss(k)); v }
}
struct Rng(u64);
impl Rng { fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } fn below(&mut self, n: u64) -> u64 { self.next() % n } fn unit(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 } }
fn hash(s: &str) -> u32 { let mut h: u32 = 2166136261; for b in s.bytes() { h ^= b as u32; h = h.wrapping_mul(16777619); } h }
fn lcg(seed: &mut u32) -> u32 { *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); *seed >> 16 }
fn main() {
    let mut c = Cache::new(2, |k: &String| k.len() * 10); for k in ["a", "bb", "a", "ccc", "bb"] { print!("{} ", c.get(k.to_string())); } println!(); for e in &c.log { match e { Ev::Hit(k) => print!("+{k} "), Ev::Miss(k) if k.len() > 1 => print!("-{k} "), Ev::Miss(_) => print!("- "), Ev::Evict { key, .. } => print!("x{key} ") } } println!("{:?}", c.log.last());
    let mut r = Rng(88172645463325252); let xs: Vec<u64> = (0..5).map(|_| r.below(100)).collect(); println!("{:?} {:.6}", xs, r.unit()); println!("{:08x} {}", hash("hello"), hash("")); let mut s = 42u32; println!("{:?}", (0..3).map(|_| lcg(&mut s)).collect::<Vec<_>>());
    let mut hist: BTreeMap<u64, usize> = BTreeMap::new(); for _ in 0..1000 { *hist.entry(r.below(6) + 1).or_insert(0) += 1; } println!("{:?} {}", hist, hist.values().sum::<usize>()); let inside = (0..10000).filter(|_| { let (x, y) = (r.unit(), r.unit()); x * x + y * y <= 1.0 }).count(); println!("{:.4}", 4.0 * inside as f64 / 10000.0);
    let mut grid = [[0u8; 8]; 4]; grid[1][2] = 1; grid[1][3] = 1; grid[1][4] = 1; for _ in 0..3 { let mut n = grid; for (r, row) in grid.iter().enumerate() { for (c, &cell) in row.iter().enumerate() { let around: u8 = (-1i32..=1).flat_map(|dr| (-1i32..=1).map(move |dc| (dr, dc))).filter(|&d| d != (0, 0)).map(|(dr, dc)| grid[(r as i32 + dr).rem_euclid(4) as usize][(c as i32 + dc).rem_euclid(8) as usize]).sum(); n[r][c] = matches!((cell, around), (1, 2) | (_, 3)) as u8; } } grid = n; } for row in &grid { println!("{}", row.iter().map(|&c| if c == 1 { '#' } else { '.' }).collect::<String>()); }
}
