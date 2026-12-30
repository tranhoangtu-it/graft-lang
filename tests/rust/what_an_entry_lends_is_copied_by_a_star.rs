use std::collections::hash_map::Entry;
use std::collections::{btree_map, BTreeMap, HashMap};
#[derive(Debug, Clone, PartialEq)]
struct Item { name: String, n: u32 }
fn put(m: &mut HashMap<String, Item>, k: &str) -> u32 {
    match m.entry(k.to_string()) {
        Entry::Occupied(mut o) => { o.get_mut().n += 1; let n = o.get().n; if n > 2 { let old = o.insert(Item { name: "new".into(), n: 0 }); return old.n * 100; } n }
        Entry::Vacant(v) => { let k = v.key().clone(); v.insert(Item { name: k, n: 1 }).n }
    }
}
fn tree(e: btree_map::Entry<'_, i32, Vec<i32>>) -> usize { e.or_default().len() }
fn main() {
    let mut m = HashMap::new();
    for k in ["a", "b", "a", "a", "a"] { println!("{}", put(&mut m, k)); }
    let mut all: Vec<_> = m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(); all.sort_by(|a, b| a.0.cmp(&b.0)); println!("{:?}", all);
    let mut t: BTreeMap<i32, i32> = (1..6).map(|x| (x, x * x)).collect();
    let mut seen = vec![];
    while let Some(e) = t.first_entry() { let (k, v) = (*e.key(), *e.get()); if v > 9 { break; } seen.push(e.remove() + k); }
    println!("{:?} {:?}", seen, t);
    if let Some(mut e) = t.last_entry() { let before = *e.get(); *e.get_mut() += 1; let after = *e.get(); let old = e.insert(before * 2); println!("{before} {after} {old}"); }
    println!("{:?}", t);
    let n = *t.entry(4).or_insert(1) + *t.entry(9).or_insert(7); println!("{n} {:?}", t);
    *t.entry(4).or_insert(1) += 5; *t.entry(10).or_insert_with(|| 3) *= 5; println!("{:?}", t);
    let x = *t.entry(10).and_modify(|v| *v += 1).or_insert(0); t.insert(10, 0); println!("{x} {:?}", t);
    let mut o: Option<i32> = None; let a = *o.get_or_insert(5); o = Some(a + 1); let b = *o.get_or_insert_with(|| 9); o = None; println!("{a} {b} {:?}", o);
    let mut v: BTreeMap<i32, Vec<i32>> = BTreeMap::new(); println!("{}", tree(v.entry(1))); v.entry(1).or_default().push(4); println!("{} {:?}", tree(v.entry(1)), v);
    let mut c: HashMap<char, usize> = HashMap::new();
    for ch in "hello".chars() { let n = c.entry(ch).or_insert(0); *n += 1; let m = *n; println!("{ch}{m}"); }
}
