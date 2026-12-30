use std::collections::{BTreeMap, BinaryHeap, HashMap, VecDeque};
fn main() {
    let mut m: HashMap<u8, VecDeque<i32>> = HashMap::new();
    println!("{:?}", m.entry(1).or_default().pop_front()); m.entry(1).or_default().push_back(3);
    println!("{:?}", m.entry(1).or_default().front()); println!("{:?}", m.entry(1).or_default().len());
    println!("{:?}", m.entry(2).or_default().front()); println!("{:?}", m.entry(3).or_default().back()); println!("{}", m.len());
    let mut h: HashMap<&str, BinaryHeap<i32>> = HashMap::new(); println!("{:?}", h.entry("a").or_default().peek()); h.entry("a").or_default().push(4); println!("{:?}", h.entry("a").or_default().peek()); println!("{}", h.len());
    let mut s: BTreeMap<i32, String> = BTreeMap::new(); println!("{:?} {}", s.entry(1).or_default().to_uppercase(), s.entry(2).or_insert("ab".to_string()).starts_with("a")); s.entry(1).or_default().push('q'); println!("{:?}", s);
    let mut b: BTreeMap<i32, BTreeMap<i32, char>> = BTreeMap::new(); println!("{:?}", b.entry(1).or_default().first_key_value()); b.entry(1).or_default().insert(5, 'x'); println!("{:?}", b.entry(1).or_default().last_key_value()); println!("{:?}", b);
    if let std::collections::hash_map::Entry::Occupied(e) = h.entry("a") { println!("{:?} {:#?}", e, e); }
}
