use std::fmt; use std::iter::Peekable; use std::str::Chars;
#[derive(Clone, PartialEq)] enum Tok { Num(f64), Id(String), Op(char), Open, Close }
impl fmt::Debug for Tok { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { match self { Tok::Num(n) => write!(f, "{n}"), Tok::Id(s) => write!(f, "${s}"), Tok::Op(c) => write!(f, "'{c}'"), Tok::Open => f.write_str("("), Tok::Close => f.write_str(")") } } }
#[derive(Debug)] enum LexError { Bad { c: char, at: usize }, Number(std::num::ParseFloatError) }
impl fmt::Display for LexError { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { match self { LexError::Bad { c, at } => write!(f, "bad {c:?} at {at}"), LexError::Number(e) => write!(f, "number: {e}") } } }
impl std::error::Error for LexError {}
impl From<std::num::ParseFloatError> for LexError { fn from(e: std::num::ParseFloatError) -> Self { LexError::Number(e) } }
fn number(it: &mut Peekable<Chars>) -> Result<Tok, LexError> { let mut s = String::new(); while let Some(&c) = it.peek() { if c.is_ascii_digit() || c == '.' { s.push(c); it.next(); } else { break; } } Ok(Tok::Num(s.parse()?)) }
fn lex(s: &str) -> Result<Vec<Tok>, LexError> {
    let mut out = vec![]; let mut it = s.chars().peekable(); let mut at = 0;
    while let Some(&c) = it.peek() {
        match c {
            ' ' => { it.next(); }
            '0'..='9' | '.' => out.push(number(&mut it)?),
            '+' | '-' | '*' | '/' => { out.push(Tok::Op(c)); it.next(); }
            '(' => { out.push(Tok::Open); it.next(); } ')' => { out.push(Tok::Close); it.next(); }
            c if c.is_alphabetic() => { let mut id = String::new(); while let Some(c) = it.next_if(|c| c.is_alphanumeric()) { id.push(c); } out.push(Tok::Id(id)); }
            c => return Err(LexError::Bad { c, at }),
        }
        at += 1;
    }
    Ok(out)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("{:?}", lex("1.5 + (x1*20)")?); println!("{:?}", lex("1..5").map_err(|e| e.to_string())); println!("{:?}", lex("a # b"));
    match lex("$") { Err(e) => println!("{e} | {e:?}"), Ok(t) => println!("{t:#?}") }
    println!("{:#?}", lex("(1)")?); Ok(())
}
