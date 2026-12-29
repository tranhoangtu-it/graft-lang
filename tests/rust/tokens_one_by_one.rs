use std::iter::Peekable;
struct Tokens<I: Iterator<Item = char>> { chars: Peekable<I>, line: usize }
impl<I: Iterator<Item = char>> Tokens<I> {
    fn new(it: I) -> Self { Tokens { chars: it.peekable(), line: 1 } }
    fn while_<F: Fn(char) -> bool>(&mut self, f: F) -> String { let mut s = String::new(); while let Some(&c) = self.chars.peek() { if f(c) { s.push(c); self.chars.next(); } else { break; } } s }
}
#[derive(Debug, PartialEq, Clone)]
enum Tok { Id(String), Num(u64), Str(String), Sym(char) }
impl<I: Iterator<Item = char>> Iterator for Tokens<I> {
    type Item = Result<Tok, String>;
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let c = *self.chars.peek()?;
            if c == '\n' { self.line += 1; }
            if c.is_whitespace() { self.chars.next(); continue; }
            return Some(if c.is_ascii_digit() { Ok(Tok::Num(self.while_(|c| c.is_ascii_digit()).parse().unwrap())) }
                else if c.is_alphabetic() { Ok(Tok::Id(self.while_(|c| c.is_alphanumeric() || c == '_'))) }
                else if c == '"' { self.chars.next(); let s = self.while_(|c| c != '"'); if self.chars.next().is_none() { Err(format!("line {}: open string", self.line)) } else { Ok(Tok::Str(s)) } }
                else { self.chars.next(); Ok(Tok::Sym(c)) });
        }
    }
}
fn total(it: impl Iterator<Item = u64>) -> u64 { it.sum() }
fn longest<'a, I>(it: I) -> Option<&'a str> where I: IntoIterator<Item = &'a str> { it.into_iter().max_by_key(|s| s.len()) }
fn main() {
    let src = "let x_1 = 42 + foo(\"a b\");\nend";
    let toks: Result<Vec<Tok>, String> = Tokens::new(src.chars()).collect();
    println!("{:?}", toks);
    println!("{:?}", Tokens::new("a\n \"b".chars()).collect::<Vec<_>>());
    println!("{}", total(Tokens::new("1 x 20 300".chars()).filter_map(|t| match t { Ok(Tok::Num(n)) => Some(n), _ => None }).collect::<Vec<_>>().into_iter()));
    println!("{:?} {:?}", longest(["a", "ccc", "bb"]), longest("x yy z".split(' ')));
}
