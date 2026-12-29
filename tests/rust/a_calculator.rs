use std::collections::HashMap;
use std::fmt;
#[derive(Debug, Clone)] enum Expr { Num(f64), Var(String), Bin(Box<Expr>, char, Box<Expr>), Neg(Box<Expr>), Call { name: String, args: Vec<Expr> }, Let(String, Box<Expr>) }
#[derive(Debug, PartialEq)] enum Err { Unexpected(Option<char>, usize), Unknown(String), Div }
impl fmt::Display for Err { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { match self { Err::Unexpected(Some(c), at) => write!(f, "unexpected {:?} at {}", c, at), Err::Unexpected(None, _) => f.write_str("unexpected end"), Err::Unknown(n) => write!(f, "unknown name `{}`", n), Err::Div => write!(f, "division by zero") } } }
type Res<T> = std::result::Result<T, Err>;
struct Parser<'a> { src: &'a [u8], pos: usize }
impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self { Parser { src: s.as_bytes(), pos: 0 } }
    fn peek(&mut self) -> Option<u8> { while self.src.get(self.pos).map_or(false, |c| c.is_ascii_whitespace()) { self.pos += 1; } self.src.get(self.pos).copied() }
    fn eat(&mut self, c: u8) -> bool { if self.peek() == Some(c) { self.pos += 1; true } else { false } }
    fn fail<T>(&mut self) -> Res<T> { let c = self.peek().map(char::from); Err(Err::Unexpected(c, self.pos)) }
    fn name(&mut self) -> String { let s = self.pos; while self.pos < self.src.len() && (self.src[self.pos].is_ascii_alphanumeric() || self.src[self.pos] == b'_') { self.pos += 1; } String::from_utf8(self.src[s..self.pos].to_vec()).unwrap() }
    fn expr(&mut self, min: u8) -> Res<Expr> {
        let mut l = match self.peek() { Some(b'(') => { self.pos += 1; let e = self.expr(0)?; if !self.eat(b')') { return self.fail(); } e } Some(b'-') => { self.pos += 1; Expr::Neg(Box::new(self.expr(5)?)) } Some(c) if c.is_ascii_digit() => { let s = self.pos; while self.pos < self.src.len() && matches!(self.src[self.pos], b'0'..=b'9' | b'.') { self.pos += 1; } Expr::Num(std::str::from_utf8(&self.src[s..self.pos]).unwrap().parse().unwrap()) }
            Some(c) if c.is_ascii_alphabetic() => { let n = self.name(); if n == "let" { self.peek(); let v = self.name(); if !self.eat(b'=') { return self.fail(); } return Ok(Expr::Let(v, Box::new(self.expr(0)?))); } if self.eat(b'(') { let mut args = vec![]; if !self.eat(b')') { loop { args.push(self.expr(0)?); if self.eat(b',') { continue; } if self.eat(b')') { break; } return self.fail(); } } Expr::Call { name: n, args } } else { Expr::Var(n) } } _ => return self.fail() };
        loop { let (op, lp, rp) = match self.peek() { Some(c @ (b'+' | b'-')) => (c, 1, 2), Some(c @ (b'*' | b'/')) => (c, 3, 4), Some(c @ b'^') => (c, 7, 6), _ => break }; if lp < min { break; } self.pos += 1; let r = self.expr(rp)?; l = Expr::Bin(Box::new(l), op as char, Box::new(r)); } Ok(l)
    }
    fn all(mut self) -> Res<Expr> { let e = self.expr(0)?; if self.peek().is_some() { return self.fail(); } Ok(e) }
}
#[derive(Default)] struct Env { vars: HashMap<String, f64>, steps: usize }
impl Env { fn eval(&mut self, e: &Expr) -> Res<f64> { self.steps += 1; Ok(match e { Expr::Num(n) => *n, Expr::Var(v) => *self.vars.get(v).ok_or_else(|| Err::Unknown(v.clone()))?, Expr::Neg(e) => -self.eval(e)?, Expr::Let(n, e) => { let v = self.eval(e)?; self.vars.insert(n.clone(), v); v } Expr::Bin(l, op, r) => { let (l, r) = (self.eval(l)?, self.eval(r)?); match op { '+' => l + r, '-' => l - r, '*' => l * r, '/' if r == 0.0 => return Err(Err::Div), '/' => l / r, '^' => l.powf(r), _ => unreachable!() } } Expr::Call { name, args } => { let a = args.iter().map(|a| self.eval(a)).collect::<Res<Vec<f64>>>()?; match (name.as_str(), a.as_slice()) { ("max", [a, b]) => a.max(*b), ("sqrt", [x]) => x.sqrt(), ("sum", all) => all.iter().sum(), _ => return Err(Err::Unknown(format!("{}/{}", name, a.len()))) } } }) } }
fn main() { let mut env = Env::default(); for s in ["1 + 2 * 3", "-(2 - 5) ^ 2", "2 ^ 3 ^ 2", "let x = 10 / 4", "x * 2 - max(1, x)", "sum(1, 2, 3) + sqrt(16)", "1 / 0", "y + 1", "(1 + ", "3 $ 4", "sqrt(1, 2)", "sum()"] { match Parser::new(s).all().and_then(|e| env.eval(&e)) { Ok(v) => println!("{s} = {v}"), Err(e) => println!("{s}: {e}") } } println!("{} {:?}", env.steps, env.vars); println!("{:?}", Parser::new("-a*2").all()); }
