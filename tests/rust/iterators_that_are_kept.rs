use std::iter::Peekable;
use std::str::Chars;
#[derive(Debug, Clone, PartialEq)] enum Tok { Num(f64), Op(char), Id(String) }
struct Lexer<'a> { chars: Peekable<Chars<'a>>, line: usize }
impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self { Lexer { chars: src.chars().peekable(), line: 1 } }
    fn next_tok(&mut self) -> Option<Tok> {
        while let Some(&c) = self.chars.peek() { if c.is_whitespace() { if c == '\n' { self.line += 1; } self.chars.next(); } else { break; } }
        let c = *self.chars.peek()?;
        if c.is_ascii_digit() { let mut s = String::new(); while let Some(&d) = self.chars.peek() { if d.is_ascii_digit() || d == '.' { s.push(d); self.chars.next(); } else { break; } } return Some(Tok::Num(s.parse().unwrap())); }
        if c.is_alphabetic() { let mut s = String::new(); while let Some(d) = self.chars.next_if(|x| x.is_alphanumeric()) { s.push(d); } return Some(Tok::Id(s)); }
        self.chars.next().map(Tok::Op)
    }
}
impl<'a> Iterator for Lexer<'a> { type Item = Tok; fn next(&mut self) -> Option<Tok> { self.next_tok() } }
struct Pairs<I: Iterator<Item = i32>> { inner: Peekable<I> }
impl<I: Iterator<Item = i32>> Pairs<I> { fn new(inner: I) -> Self { Pairs { inner: inner.peekable() } } }
impl<I: Iterator<Item = i32>> Iterator for Pairs<I> { type Item = (i32, i32); fn next(&mut self) -> Option<Self::Item> { let a = self.inner.next()?; let b = *self.inner.peek()?; Some((a, b)) } }
fn total<I: IntoIterator<Item = i32>>(items: I) -> i32 { items.into_iter().sum() }
fn longest<'a, I>(items: I) -> &'a str where I: Iterator<Item = &'a str> { items.max_by_key(|s| s.len()).unwrap_or("") }
fn show_all(items: impl Iterator<Item = impl std::fmt::Display>) -> String { items.map(|x| x.to_string()).collect::<Vec<_>>().join("+") }
fn evens(limit: u32) -> impl Iterator<Item = u32> { (0..limit).step_by(2) }
fn boxed(up: bool) -> Box<dyn Iterator<Item = i32>> { if up { Box::new(1..4) } else { Box::new((1..4).rev()) } }
fn main() {
    let toks: Vec<Tok> = Lexer::new("x1 + 3.5\n * y").collect();
    println!("{:?}", toks);
    println!("{:?}", Pairs::new(vec![1, 2, 3].into_iter()).collect::<Vec<_>>());
    println!("{:?}", Pairs::new(1..5).map(|(a, b)| a * b).collect::<Vec<_>>());
    println!("{} {} {}", total(vec![1, 2]), total(1..=4), total([5, 6].iter().copied()));
    println!("{}", longest("a bcd ef".split(' ')));
    println!("{} {}", show_all([1, 2].iter()), show_all(vec!["a", "b"].into_iter()));
    println!("{:?} {:?}", evens(7).collect::<Vec<_>>(), boxed(false).chain(boxed(true)).collect::<Vec<_>>());
}
