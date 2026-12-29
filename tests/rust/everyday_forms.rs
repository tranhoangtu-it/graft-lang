use std::collections::{BTreeMap, HashMap};
#[derive(Debug, Clone)]
struct Rec { name: String, score: i64, tag: Option<char> }
struct Pt(i64, i64);
type Words<'a> = Vec<&'a str>;
struct Lex { text: Vec<char>, pos: usize }
impl Lex {
    fn peek(&self) -> Option<char> { self.text.get(self.pos).copied() }
    fn number(&mut self) -> i64 {
        let mut n = 0;
        while let Some(d @ '0'..='9') = self.peek() { n = n * 10 + d.to_digit(10).unwrap() as i64; self.pos += 1; }
        n
    }
    fn term(&mut self) -> i64 {
        let mut left = self.number();
        while let Some(op @ ('*' | '/')) = self.peek() { self.pos += 1; let r = self.number(); left = if op == '*' { left * r } else { left / r }; }
        left
    }
    fn expr(&mut self) -> i64 {
        let mut left = self.term();
        while let Some(op @ ('+' | '-')) = self.peek() { self.pos += 1; let r = self.term(); if op == '+' { left += r } else { left -= r } }
        left
    }
}
struct Shop { items: HashMap<String, Rec>, slots: Vec<Rec>, sum: i64 }
impl Shop {
    fn add(&mut self, name: &str, n: i64) {
        self.items.entry(name.to_string()).and_modify(|r| r.score += n).or_insert_with(|| Rec { name: name.to_string(), score: n, tag: None });
    }
    fn take(&mut self, name: &str, n: i64) -> Option<i64> {
        let r = self.items.get_mut(name)?;
        r.score = r.score.checked_sub(n)?;
        if r.score == 0 { r.tag = Some('!'); }
        Some(r.score)
    }
    fn buy(&mut self, i: usize) -> bool {
        let s = &mut self.slots[i];
        s.score -= 1;
        self.sum += 2;
        self.slots.iter().all(|s| s.score == 0)
    }
}
fn small(x: Option<i64>) -> String {
    if let Some(n @ 1..=9) = x { format!("small {n}") } else { "other".to_string() }
}
fn capital(w: &str) -> String {
    let mut cs = w.chars();
    match cs.next() { Some(c) => c.to_uppercase().chain(cs).collect(), None => String::new() }
}
fn runs(input: &str) -> Vec<(char, usize)> {
    input.chars().fold(Vec::new(), |mut runs, c| {
        match runs.last_mut() { Some((last, n)) if *last == c => *n += 1, _ => runs.push((c, 1)) }
        runs
    })
}
fn find(grid: &[Vec<u8>], mark: u8) -> Option<(usize, usize)> {
    grid.iter().enumerate().find_map(|(r, row)| row.iter().position(|&b| b == mark).map(|c| (r, c)))
}
fn main() {
    println!("{}", Lex { text: "12+3*4-10/3*2".chars().collect(), pos: 0 }.expr());
    println!("{} {} {}", small(Some(5)), small(Some(50)), small(None));
    let mut shop = Shop { items: HashMap::new(), slots: vec![Rec { name: "a".into(), score: 1, tag: None }], sum: 0 };
    shop.add("x", 3); shop.add("x", 4); shop.add("y", 1);
    println!("{:?} {:?} {:?} {:?}", shop.take("x", 2), shop.take("z", 1), shop.take("y", 1), shop.items["y"].tag);
    println!("{} {}", shop.buy(0), shop.sum);
    let recs = vec![Rec { name: "n1".into(), score: 4, tag: Some('q') }, Rec { name: "n2".into(), score: 7, tag: None }];
    for Rec { name, score, .. } in &recs { println!("{name}:{score}"); }
    for Pt(x, y) in [Pt(1, 2), Pt(3, 4)] { print!("{} ", x * y); }
    println!("{} {} {}", capital("word"), capital(""), capital("x"));
    println!("{:?} {:?}", runs("aabccc"), runs(""));
    println!("{:?} {:?}", find(&[vec![1, 2], vec![3, 4]], 3), find(&[vec![1]], 9));
    let calls: &[(u32, u8)] = &[(0, 5), (0, 2)];
    println!("{} {}", calls.len(), calls.iter().map(|&(t, f)| t + f as u32).sum::<u32>());
    let w: Words = "a b c".split(' ').collect(); println!("{}", w.len());
    let mut count: BTreeMap<char, i32> = BTreeMap::new();
    for c in "hello".chars() { count.entry(c).and_modify(|n| *n += 1).or_insert(1); }
    println!("{:?}", count);
}
