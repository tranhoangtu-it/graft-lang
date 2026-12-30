use std::collections::{HashMap, HashSet};
struct Pool { reserved: HashMap<u32, String>, free: HashSet<u32> }
impl Pool {
    fn release(&mut self) -> Vec<(u32, String)> {
        let mut all: Vec<(u32, String)> = self.reserved.drain().collect();
        all.sort();
        all
    }
}
fn main() {
    let mut pool = Pool { reserved: HashMap::new(), free: HashSet::new() };
    pool.reserved.insert(2, "b".to_string());
    pool.reserved.insert(1, "a".to_string());
    pool.free.insert(9);
    pool.free.insert(4);
    println!("{:?} {} {}", pool.release(), pool.reserved.len(), pool.free.len());
    let mut gone: Vec<u32> = pool.free.drain().collect();
    gone.sort();
    println!("{:?} {}", gone, pool.free.is_empty());
    let mut counts: HashMap<&str, i32> = HashMap::new();
    counts.insert("x", 1);
    let total: i32 = counts.drain().map(|(_, n)| n).sum();
    println!("{} {}", total, counts.len());
    let mut list = vec![1, 2, 3, 4];
    let cut: Vec<i32> = list.drain(1..3).collect();
    println!("{:?} {:?}", cut, list);
    for (k, v) in counts.drain() { println!("{} {}", k, v); }
    pool.reserved.insert(7, "z".to_string());
    for (k, v) in pool.reserved.drain() { println!("{} {}", k, v); }
    println!("{}", pool.reserved.len());
}
