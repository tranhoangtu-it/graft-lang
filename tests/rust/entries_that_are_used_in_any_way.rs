// An entry is made wherever `or_default()` is called, whatever is done with it.
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
#[derive(Debug, Default, Clone)]
struct S { v: Vec<i32>, name: String, on: bool, cells: [u8; 2] }
fn size(v: &Vec<u32>) -> usize { v.len() }
fn sum(v: &[u32]) -> u32 { v.iter().sum() }
fn add(v: &mut Vec<u32>, x: u32) { v.push(x); }
fn text(s: &str) -> usize { s.len() }
fn main() {
    let mut m: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    println!("{} {}", size(m.entry(1).or_default()), sum(m.entry(2).or_default()));
    add(m.entry(3).or_default(), 7);
    add(m.entry(3).or_insert(vec![1]), 8);
    add(m.entry(4).or_insert_with(Vec::new), 9);
    println!("{:?}", m);
    println!("{:?}", m.entry(5).or_default().binary_search(&1)); println!("{:?}", m.entry(6).or_default().chunks(2).count());
    println!("{:?}", m.entry(7).or_default().split_first());
    println!("{:?}", m.entry(3).or_default()[0]);
    m.entry(3).or_default()[0] += 1;
    m.entry(3).or_default().iter_mut().for_each(|x| *x *= 2);
    if let Some(x) = m.entry(3).or_default().iter_mut().find(|x| **x == 16) { *x = 1; }
    if let Some(x) = m.entry(8).or_default().iter_mut().max() { *x = 1; }
    for x in m.entry(3).or_default().iter_mut().rev() { *x += 1; }
    for (i, x) in m.entry(3).or_default().iter_mut().enumerate() { *x += i as u32; }
    for x in m.entry(9).or_default().iter_mut().filter(|x| **x > 2) { *x += 1; }
    println!("{:?}", m);
    let v = m.entry(10).or_default();
    v.push(1);
    v.push(2);
    let n = *m.entry(10).or_insert(vec![]).last_mut().unwrap();
    println!("{} {:?}", n, m.get(&10));
    let mut c: BTreeMap<&str, i32> = BTreeMap::new();
    let old = *c.entry("a").or_insert(5);
    c.insert("a", 9);
    println!("{} {:?}", old, c);
    (*c.entry("b").or_insert(3)) += 1;
    *c.entry("b").or_insert(3) *= 2;
    let r = &mut *c.entry("b").or_insert(1);
    *r += 1;
    println!("{:?} {}", c, -*c.get(&"a").unwrap());
    println!("{} {}", -*c.entry("a").or_insert(1), *c.entry("z").or_insert(4) < 5);
    println!("{}", c.entry("y").or_insert(0).saturating_sub(3)); println!("{:?}", c);
    let mut s: BTreeMap<u8, S> = BTreeMap::new();
    println!("{}", s.entry(1).or_default().cells[1]); println!("{}", s.entry(2).or_default().cells.len());
    s.entry(3).or_default().cells[1] += 4;
    s.entry(3).or_default().v.push(1);
    s.entry(4).or_default().on = true;
    println!("{}", !s.entry(5).or_default().on); println!("{}", text(&s.entry(6).or_default().name));
    println!("{:?}", s);
    let mut t: BTreeMap<u8, String> = BTreeMap::new();
    println!("{}", t.entry(1).or_default().trim()); println!("{:?}", t.entry(2).or_default().to_uppercase());
    *t.entry(3).or_default() += "x";
    t.entry(3).or_default().push_str("yz");
    if *t.entry(3).or_default() == "xyz" && t.entry(4).or_insert("q".to_string()) == "q" { println!("{:?}", t); }
    let u = t.entry(5).or_insert_with(|| "five".to_string()).clone() + "!";
    println!("{u} {}", t.len());
    let mut q: HashMap<u8, VecDeque<u8>> = HashMap::new();
    println!("{:?}", q.entry(1).or_default().front()); println!("{:?}", q.entry(1).or_default().pop_front());
    let mut h: BTreeMap<u8, HashSet<u8>> = BTreeMap::new();
    println!("{} {}", h.entry(1).or_default().insert(3), h.entry(2).or_default().is_subset(&HashSet::new()));
    println!("{}", h.len());
    let mut o: Option<u8> = None;
    println!("{}", *o.get_or_insert(3) + 1); println!("{}", *o.get_or_insert_with(|| 9) as f64 / 2.0);
    *o.get_or_insert(1) += 1;
    println!("{:?}", o);
}
