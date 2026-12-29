use std::collections::{BTreeMap, HashMap, VecDeque};
#[derive(Debug, Clone, Default, PartialEq)]
struct Item { id: u32, name: String, count: i32, tags: Vec<String> }
#[derive(Debug, Default)]
struct Store { items: Vec<Item>, by_name: HashMap<String, Item>, log: Vec<String>, best: Option<Item> }
impl Store {
    fn find_mut(&mut self, id: u32) -> Option<&mut Item> { self.items.iter_mut().find(|i| i.id == id) }
    fn by_loop(&mut self, id: u32) -> Option<&mut Item> { for item in self.items.iter_mut() { if item.id == id { return Some(item); } } None }
    fn named(&mut self, name: &str) -> &mut Item { self.by_name.entry(name.to_string()).or_insert_with(|| Item { id: 99, name: name.to_string(), ..Default::default() }) }
    fn count_of(&mut self, id: u32) -> Result<&mut i32, String> { let item = self.find_mut(id).ok_or_else(|| format!("no item {}", id))?; Ok(&mut item.count) }
    fn first_or_new(&mut self) -> &mut Item { if self.items.is_empty() { self.items.push(Item::default()); } &mut self.items[0] }
    fn best_mut(&mut self) -> Option<&mut Item> { self.best.as_mut() }
    fn add(&mut self, id: u32, n: i32) -> &mut Self { self.items.push(Item { id, name: format!("i{id}"), count: n, tags: vec![] }); self }
    fn bump(&mut self, id: u32) -> Result<i32, String> { let c = self.count_of(id)?; *c += 1; let now = *c; self.log.push(format!("bump {id}")); Ok(now) }
}
fn larger<'a>(a: &'a mut i32, b: &'a mut i32) -> &'a mut i32 { if *a > *b { a } else { b } }
fn cell(grid: &mut Vec<Vec<char>>, x: usize, y: usize) -> Option<&mut char> { grid.get_mut(y)?.get_mut(x) }
struct Pool { slots: [i32; 4], used: usize }
impl Pool { fn slot(&mut self, i: usize) -> &mut i32 { self.used += 1; &mut self.slots[i] } }
fn split(pair: &mut (String, i32)) -> (&mut String, &mut i32) { (&mut pair.0, &mut pair.1) }
fn main() {
    let mut s = Store::default();
    s.add(1, 5).add(2, 7).add(3, -2);
    if let Some(item) = s.find_mut(2) { item.count *= 10; item.tags.push("hot".into()); }
    match s.by_loop(3) { Some(i) => i.name.push_str("-x"), None => println!("none") }
    if s.by_loop(9).is_none() { println!("no 9"); }
    s.named("a").count += 3; s.named("a").count += 4; s.named("b").tags.push("t".to_string());
    println!("{} {}", s.by_name["a"].count, s.by_name["b"].tags.len());
    *s.count_of(1).unwrap() = 42;
    println!("{:?} {:?}", s.bump(1), s.bump(8));
    s.first_or_new().name = String::from("first");
    if let Some(b) = s.best_mut() { b.count = 1; }
    s.best = Some(Item { id: 7, ..Default::default() });
    if let Some(b) = s.best_mut() { b.count = 1; }
    println!("{:?}", s.best);
    println!("{:?}", s.items);
    let (mut a, mut b) = (3, 9);
    *larger(&mut a, &mut b) = 0;
    *larger(&mut a, &mut b) += 100;
    println!("{a} {b}");
    let r = larger(&mut a, &mut b); *r -= 1; let copy = *r; *r += 5; println!("{copy} {a} {b}");
    let mut grid = vec![vec!['.'; 3]; 2];
    if let Some(c) = cell(&mut grid, 1, 1) { *c = '#'; }
    if let Some(c) = cell(&mut grid, 5, 1) { *c = '!'; }
    println!("{:?}", grid);
    let mut p = Pool { slots: [0; 4], used: 0 };
    *p.slot(2) = 8; *p.slot(2) += 1; let v = *p.slot(2); *p.slot(0) = v * 2;
    println!("{:?} {}", p.slots, p.used);
    let mut pair = ("x".to_string(), 1);
    { let (t, n) = split(&mut pair); t.push('y'); *n += 1; }
    println!("{:?}", pair);
    let mut m: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    m.entry(1).or_default().push(4); m.entry(1).or_default().push(5);
    if let Some(v) = m.get_mut(&1) { v.push(6); }
    if let Some(v) = m.get_mut(&2) { v.push(6); }
    m.get_mut(&1).unwrap().retain(|x| *x != 5);
    println!("{:?}", m);
    let mut q: VecDeque<i32> = VecDeque::from(vec![1, 2, 3]);
    if let Some(f) = q.front_mut() { *f = 10; } if let Some(f) = q.back_mut() { *f += 10; } if let Some(f) = q.get_mut(1) { *f *= 2; }
    println!("{:?}", q);
    let mut v = vec![4, 1, 3];
    if let Some(last) = v.last_mut() { *last = 7; } *v.first_mut().unwrap() += 1; v.iter_mut().for_each(|x| *x *= 2);
    let biggest = v.iter_mut().find(|x| **x > 5).map(|x| { *x += 1; *x }); println!("{:?} {:?}", biggest, v);
    let mut o = Some(3); if let Some(x) = o.as_mut() { *x += 1; } if let Some(x) = &mut o { *x += 1; } println!("{:?} {:?}", o.as_mut().map(|x| { *x += 1; *x }), o);
    let mut name: Option<String> = None; name.get_or_insert_with(|| "n".to_string()).push('!'); println!("{:?}", name);
    let taken = name.take(); println!("{:?} {:?}", taken, name);
}
