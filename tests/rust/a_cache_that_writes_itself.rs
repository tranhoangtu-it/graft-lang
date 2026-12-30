use std::collections::{HashMap, VecDeque};
use std::fmt;
struct Lru<K, V> { cap: usize, map: HashMap<K, V>, order: VecDeque<K> }
impl<K: Clone + Eq + std::hash::Hash, V> Lru<K, V> {
    fn new(cap: usize) -> Self { Lru { cap, map: HashMap::new(), order: VecDeque::with_capacity(cap) } }
    fn touch(&mut self, k: &K) { if let Some(i) = self.order.iter().position(|x| x == k) { let k = self.order.remove(i).unwrap(); self.order.push_back(k); } }
    fn get(&mut self, k: &K) -> Option<&V> { if self.map.contains_key(k) { self.touch(k); } self.map.get(k) }
    fn put(&mut self, k: K, v: V) -> Option<K> {
        let mut gone = None;
        if self.map.insert(k.clone(), v).is_some() { self.touch(&k); return None; }
        if self.order.len() == self.cap { gone = self.order.pop_front(); if let Some(g) = &gone { self.map.remove(g); } }
        self.order.push_back(k);
        gone
    }
}
impl<K: fmt::Debug + Eq + std::hash::Hash, V: fmt::Debug> fmt::Debug for Lru<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut m = f.debug_map();
        for k in &self.order { m.entry(k, &self.map[k]); }
        m.finish()
    }
}
fn main() {
    let mut c = Lru::new(2);
    println!("{:?} {:?}", c.put("a", 1), c.put("b", 2));
    println!("{:?}", c.get(&"a"));
    println!("{:?}", c.put("c", 3)); println!("{:?}", c);
    println!("{:?}", c.get(&"b")); println!("{:#?}", c);
    c.put("a", 10); println!("{c:?} {}", c.order.len());
}
