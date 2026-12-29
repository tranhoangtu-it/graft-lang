use std::collections::{HashMap, HashSet, BTreeMap, VecDeque};
#[derive(Debug, Clone)]
struct Grid { w: usize, h: usize, cells: Vec<char> }
impl Grid {
    fn parse(s: &str) -> Grid { let rows: Vec<&str> = s.lines().collect(); Grid { w: rows[0].len(), h: rows.len(), cells: rows.iter().flat_map(|r| r.chars()).collect() } }
    fn iter(&self) -> impl Iterator<Item = (usize, usize, char)> + '_ { self.cells.iter().enumerate().map(move |(i, &c)| (i % self.w, i / self.w, c)) }
    fn rows(&self) -> impl Iterator<Item = &[char]> { self.cells.chunks(self.w) }
    fn neighbours(&self, x: usize, y: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        let dirs: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];
        dirs.into_iter().map(move |(dx, dy)| (x as i32 + dx, y as i32 + dy)).filter(move |&(a, b)| a >= 0 && b >= 0 && a < self.w as i32 && b < self.h as i32).map(|(a, b)| (a as usize, b as usize))
    }
}
impl<'a> IntoIterator for &'a Grid { type Item = &'a char; type IntoIter = std::slice::Iter<'a, char>; fn into_iter(self) -> Self::IntoIter { self.cells.iter() } }
struct Tree { val: i32, kids: Vec<Tree> }
impl Tree { fn walk(&self) -> Walk<'_> { Walk { stack: vec![self] } } }
struct Walk<'a> { stack: Vec<&'a Tree> }
impl<'a> Iterator for Walk<'a> { type Item = &'a Tree; fn next(&mut self) -> Option<&'a Tree> { let t = self.stack.pop()?; for k in t.kids.iter().rev() { self.stack.push(k); } Some(t) } }
struct Words<'a> { text: &'a str }
impl<'a> Iterator for Words<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<Self::Item> {
        let t = self.text.trim_start();
        if t.is_empty() { return None; }
        let end = t.find(' ').unwrap_or(t.len());
        let (w, rest) = t.split_at(end);
        self.text = rest;
        Some(w)
    }
}
struct Lcg(u64);
impl Iterator for Lcg { type Item = u64; fn next(&mut self) -> Option<u64> { self.0 = (self.0 * 1103515245 + 12345) % 2147483648; Some(self.0) } }
fn primes() -> impl Iterator<Item = u32> { (2u32..).filter(|n| (2..*n).take_while(|d| d * d <= *n).all(|d| n % d != 0)) }
fn powers(base: u64) -> impl Iterator<Item = u64> { let mut now = 1; std::iter::from_fn(move || { let r = now; now *= base; Some(r) }) }
fn countdown(from: u32) -> Box<dyn Iterator<Item = u32>> { Box::new((1..=from).rev()) }
struct Team { names: Vec<String> }
impl IntoIterator for Team { type Item = String; type IntoIter = std::vec::IntoIter<String>; fn into_iter(self) -> Self::IntoIter { self.names.into_iter() } }
fn main() {
    let g = Grid::parse("#.#\n.#.\n##.");
    println!("{}", g.iter().filter(|&(_, _, c)| c == '#').count());
    println!("{:?}", g.iter().find(|(x, y, _)| x == y && *x == 2));
    for r in g.rows() { println!("{}", r.iter().collect::<String>()); }
    println!("{:?}", g.neighbours(0, 0).collect::<Vec<_>>());
    let mut dots = 0; for c in &g { if *c == '.' { dots += 1; } } println!("{dots}");
    let t = Tree { val: 1, kids: vec![Tree { val: 2, kids: vec![Tree { val: 3, kids: vec![] }] }, Tree { val: 4, kids: vec![] }] };
    println!("{:?} {}", t.walk().map(|t| t.val).collect::<Vec<_>>(), t.walk().map(|t| t.val).sum::<i32>());
    let text = "  the quick  brown fox ";
    for (i, w) in (Words { text }).enumerate() { print!("{i}:{w} "); } println!();
    let longest = Words { text }.max_by_key(|w| w.len()); println!("{:?}", longest);
    let caps: Vec<String> = Words { text }.map(|w| w.to_uppercase()).collect(); println!("{:?}", caps);
    let lens: HashMap<&str, usize> = Words { text }.map(|w| (w, w.len())).collect(); println!("{}", lens["quick"]);
    println!("{:?}", Lcg(42).map(|x| x % 6 + 1).take(8).collect::<Vec<_>>());
    println!("{:?} {:?}", primes().take(8).collect::<Vec<_>>(), primes().skip_while(|p| *p < 100).next());
    println!("{:?}", powers(3).take_while(|p| *p < 1000).collect::<Vec<_>>());
    println!("{:?}", countdown(4).collect::<Vec<_>>());
    let mut it = powers(2).step_by(2); println!("{:?} {:?} {:?}", it.next(), it.next(), it.next());
    for name in (Team { names: vec!["ann".into(), "bob".into()] }) { print!("{name} "); } println!();
    let mut p = primes().peekable(); let mut small = vec![]; while let Some(x) = p.next_if(|x| *x < 12) { small.push(x); } println!("{:?} {:?} {:?}", small, p.peek().copied(), p.next());
    let v = vec![1, 2, 3, 4, 5, 6];
    println!("{:?}", v.iter().scan(0, |acc, &x| { *acc += x; Some(*acc) }).collect::<Vec<i32>>());
    println!("{:?}", v.iter().inspect(|x| if **x == 2 { println!("two"); }).filter(|x| **x % 2 == 1).collect::<Vec<_>>());
    println!("{:?}", v.iter().cycle().skip(4).take(5).collect::<Vec<_>>());
    println!("{:?}", v.iter().zip(powers(10)).map(|(a, b)| *a as u64 * b).sum::<u64>());
    println!("{:?}", v.iter().copied().map_while(|x| if x < 4 { Some(x * 10) } else { None }).collect::<Vec<_>>());
    let mut chars = "key=value".chars(); let key: String = chars.by_ref().take_while(|c| *c != '=').collect(); let rest: String = chars.collect(); println!("{key} {rest}");
    let (a, b): (Vec<u64>, Vec<u64>) = powers(2).take(6).partition(|x| x % 3 == 1); println!("{:?} {:?}", a, b);
    let set: HashSet<u64> = Lcg(1).map(|x| x % 4).take(50).collect(); println!("{}", set.len());
    let m: BTreeMap<u32, usize> = primes().take(4).enumerate().map(|(i, p)| (p, i)).collect(); println!("{:?}", m);
    let q: VecDeque<u32> = primes().take(3).collect(); println!("{:?}", q);
    println!("{:?}", primes().flat_map(|p| vec![p, p * p]).take(5).collect::<Vec<_>>());
    println!("{:?} {:?}", primes().take(5).last(), primes().nth(10));
    println!("{}", primes().take(4).map(|p| p.to_string()).collect::<Vec<_>>().join("*"));
    println!("{:?}", primes().take(5).fold((0, 1u64), |(s, p), x| (s + x, p * x as u64)));
    println!("{}", powers(5).take(3).chain(powers(7).take(2)).map(|x| format!("<{x}>")).collect::<String>());
    primes().take(3).for_each(|p| print!("{p};")); println!();
    let total: u32 = primes().zip(primes().skip(1)).take_while(|(a, _)| *a < 20).filter(|(a, b)| b - a == 2).map(|(a, _)| a).sum(); println!("{total}");
}
