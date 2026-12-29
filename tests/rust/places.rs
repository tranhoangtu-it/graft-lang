use std::collections::{HashMap, VecDeque};
#[derive(Debug, Clone)]
struct Item { id: u32, name: String, n: i32 }
struct Shop { items: Vec<Item>, by: HashMap<String, Item>, best: Option<Item> }
impl Shop {
    fn add(&mut self, id: u32, by: i32) -> bool {
        if let Some(it) = self.items.iter_mut().find(|x| x.id == id) { it.n += by; it.name.push('!'); true } else { false }
    }
    fn sell(&mut self, id: u32) -> Result<i32, String> {
        let Some(it) = self.items.iter_mut().find(|x| x.id == id) else { return Err(format!("no {id}")); };
        if it.n == 0 { return Err(format!("{} sold out", it.name)); }
        it.n -= 1;
        Ok(it.n)
    }
    fn rename(&mut self, k: &str) {
        match self.by.get_mut(k) { Some(it) => it.name = k.to_uppercase(), None => println!("no {k}") }
        if let Some(b) = self.best.as_mut() { b.n *= 2; }
        if let Some(b) = &mut self.best { b.n += 1; }
    }
}
fn main() {
    let mk = |id: u32, n: i32| Item { id, name: format!("i{id}"), n };
    let mut s = Shop { items: vec![mk(1, 1), mk(2, 5)], by: HashMap::new(), best: Some(mk(9, 10)) };
    s.by.insert("a".to_string(), mk(3, 3));
    println!("{} {} {:?} {:?} {:?}", s.add(2, 3), s.add(7, 1), s.sell(1), s.sell(1), s.sell(8));
    s.rename("a"); s.rename("b");
    println!("{:?} {:?} {:?}", s.items, s.by["a"], s.best);
    let mut counts: HashMap<char, usize> = HashMap::new();
    for c in "hello".chars() { let e = counts.entry(c).or_insert(0); *e += 1; }
    for c in "lo".chars() { let e = counts.entry(c).or_insert(5); *e += 10; }
    for c in "zz".chars() { let e = counts.entry(c).or_insert(5); *e += 10; }
    let mut v: Vec<_> = counts.into_iter().collect(); v.sort();
    println!("{:?}", v);
    let mut grid = vec![vec![1, 2], vec![3, 4]];
    for row in grid.iter_mut() { for x in row.iter_mut() { *x *= 2; } }
    for (i, row) in grid.iter_mut().enumerate() { for (j, x) in row.iter_mut().enumerate() { *x += i * 10 + j; } }
    grid.iter_mut().for_each(|r| r.push(0));
    let last = grid.last_mut().unwrap(); last[0] = 99; last.push(7);
    if let Some(first) = grid.first_mut() { first.clear(); }
    println!("{:?}", grid);
    let mut runs: Vec<(char, usize)> = Vec::new();
    for c in "aabccc".chars() { match runs.last_mut() { Some(r) => { if r.0 == c { r.1 += 1 } else { runs.push((c, 1)) } } None => runs.push((c, 1)) } }
    println!("{:?}", runs);
    let mut m: HashMap<&str, Vec<i32>> = HashMap::new();
    m.entry("x").or_default().push(1);
    m.entry("x").or_insert_with(Vec::new).push(2);
    for v in m.values_mut() { v.push(3); }
    for (_, v) in m.iter_mut() { v.push(4); }
    m.get_mut("x").unwrap().push(5);
    println!("{:?}", m["x"]);
    let mut q: VecDeque<i32> = VecDeque::from(vec![1, 2, 3]);
    if let Some(f) = q.front_mut() { *f = 10; }
    if let Some(b) = q.back_mut() { *b += 1; }
    if let Some(x) = q.get_mut(1) { *x = 0; }
    println!("{:?}", q);
    let mut stack = vec![3];
    while let Some(t) = stack.last_mut() { if *t == 0 { stack.pop(); } else { *t -= 1; } }
    let mut it = Item { id: 1, name: "q".into(), n: 0 };
    let r = &mut it; r.n = 4; r.name.push('x');
    println!("{} {:?}", stack.len(), it);
    let total: i32 = s.items.iter().map(|i| i.n).sum();
    println!("{total}");
}
