use std::fmt::Debug;
trait Container { type Item; const KIND: &'static str; fn get(&self, i: usize) -> Option<&Self::Item>; fn first(&self) -> Option<&Self::Item> { self.get(0) } fn size(&self) -> usize; }
struct Row { cells: Vec<i32> }
impl Container for Row { type Item = i32; const KIND: &'static str = "row"; fn get(&self, i: usize) -> Option<&i32> { self.cells.get(i) } fn size(&self) -> usize { self.cells.len() } }
struct Names(Vec<String>);
impl Container for Names { type Item = String; const KIND: &'static str = "names"; fn get(&self, i: usize) -> Option<&String> { self.0.get(i) } fn size(&self) -> usize { self.0.len() } }
fn describe<C: Container>(c: &C) -> String where C::Item: Debug { format!("{} of {}: first {:?}", C::KIND, c.size(), c.first()) }
trait Parser { type Output; fn parse(&self, s: &str) -> Option<(Self::Output, String)>; }
struct Digit; struct Letter;
impl Parser for Digit { type Output = u32; fn parse(&self, s: &str) -> Option<(u32, String)> { let c = s.chars().next()?; Some((c.to_digit(10)?, s[1..].to_string())) } }
impl Parser for Letter { type Output = char; fn parse(&self, s: &str) -> Option<(char, String)> { let c = s.chars().next().filter(|c| c.is_alphabetic())?; Some((c, s[c.len_utf8()..].to_string())) } }
struct Pair<A, B>(A, B);
impl<A: Parser, B: Parser> Parser for Pair<A, B> { type Output = (A::Output, B::Output); fn parse(&self, s: &str) -> Option<(Self::Output, String)> { let (a, rest) = self.0.parse(s)?; let (b, rest) = self.1.parse(&rest)?; Some(((a, b), rest)) } }
fn main() {
    println!("{}", describe(&Row { cells: vec![4, 5] }));
    println!("{}", describe(&Names(vec![])));
    println!("{:?}", Pair(Digit, Letter).parse("7xyz"));
    println!("{:?}", Pair(Letter, Pair(Digit, Digit)).parse("a12").map(|(v, _)| v));
    println!("{:?}", Letter.parse("9").is_none());
}
