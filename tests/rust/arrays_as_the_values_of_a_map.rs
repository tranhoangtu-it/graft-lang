// A new array has as many elements as its type says, also inside of a map.
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
#[derive(Default, Debug)]
struct Game { scores: BTreeMap<String, [u32; 3]>, board: [[u8; 2]; 2], nested: BTreeMap<u8, BTreeMap<u8, [i64; 2]>> }
impl Game {
    fn hit(&mut self, who: &str, at: usize) { self.scores.entry(who.to_string()).or_default()[at] += 1; }
    fn best(&self, who: &str) -> [u32; 3] { self.scores.get(who).copied().unwrap_or_default() }
}
fn count(words: &[&str], m: &mut HashMap<usize, [i32; 2]>) {
    for (i, w) in words.iter().enumerate() { m.entry(w.len()).or_default()[i % 2] += 1; }
}
fn main() {
    let mut g = Game::default();
    g.hit("ann", 1);
    g.hit("ann", 1);
    g.hit("bob", 2);
    println!("{:?} {:?} {:?}", g, g.best("ann"), g.best("eve"));
    g.nested.entry(1).or_default().entry(2).or_default()[1] = 5;
    println!("{:?}", g.nested);
    let old = std::mem::take(&mut g.board);
    println!("{:?} {:?}", old, g.board);
    let mut m = HashMap::new();
    count(&["a", "bb", "cc"], &mut m);
    let mut all: Vec<_> = m.into_iter().collect();
    all.sort();
    println!("{:?}", all);
    let mut a = [1, 2, 3];
    let b = std::mem::take(&mut a);
    println!("{:?} {:?} {}", a, b, a.len());
    let mut v = vec![1, 2, 3];
    let w = std::mem::take(&mut v);
    println!("{:?} {:?}", v, w);
    let mut e: BTreeMap<char, [[u8; 2]; 2]> = BTreeMap::new();
    e.entry('x').or_default()[1][0] = 9;
    let row = e.entry('y').or_default();
    row[0][1] = 3;
    *e.entry('z').or_default() = [[1, 1], [2, 2]];
    println!("{:?}", e);
    for (k, r) in [("a", 1), ("b", 2)] {
        let mut c: BTreeMap<&str, [f64; 2]> = BTreeMap::new();
        c.entry(k).or_insert_with(Default::default)[1] += r as f64;
        println!("{:?}", c);
    }
    let cell: RefCell<BTreeMap<u8, [u8; 2]>> = RefCell::new(BTreeMap::new());
    cell.borrow_mut().entry(1).or_default()[0] += 1;
    println!("{:?}", cell.borrow());
    let o: Option<[u8; 2]> = None;
    println!("{:?}", o.unwrap_or_default());
    let mut counts: HashMap<&str, i32> = HashMap::new();
    *counts.entry("k").or_default() += 1;
    println!("{:?}", counts);
}
