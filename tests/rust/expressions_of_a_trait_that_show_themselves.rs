use std::fmt;
use std::collections::HashMap;
#[derive(Debug, Clone, PartialEq)] enum Token { Num(f64), Op(char), LParen, RParen, Ident(String) }
#[derive(Debug)] enum ParseError { UnexpectedChar(char, usize), UnexpectedEnd, UnknownVar(String), DivZero }
impl fmt::Display for ParseError { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { match self { ParseError::UnexpectedChar(c, i) => write!(f, "unexpected '{}' at {}", c, i), ParseError::UnexpectedEnd => write!(f, "unexpected end"), ParseError::UnknownVar(v) => write!(f, "unknown variable {}", v), ParseError::DivZero => f.write_str("division by zero") } } }
impl std::error::Error for ParseError {}
trait Expr: fmt::Debug { fn eval(&self, env: &HashMap<String, f64>) -> Result<f64, ParseError>; fn show(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result; }
#[derive(Debug)] struct Num(f64);
#[derive(Debug)] struct Var(String);
#[derive(Debug)] struct Bin { op: char, l: Box<dyn Expr>, r: Box<dyn Expr> }
impl Expr for Num { fn eval(&self, _: &HashMap<String, f64>) -> Result<f64, ParseError> { Ok(self.0) } fn show(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}", self.0) } }
impl Expr for Var { fn eval(&self, env: &HashMap<String, f64>) -> Result<f64, ParseError> { env.get(&self.0).copied().ok_or_else(|| ParseError::UnknownVar(self.0.clone())) } fn show(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) } }
impl Expr for Bin {
    fn eval(&self, env: &HashMap<String, f64>) -> Result<f64, ParseError> { let (a, b) = (self.l.eval(env)?, self.r.eval(env)?); match self.op { '+' => Ok(a + b), '-' => Ok(a - b), '*' => Ok(a * b), '/' if b == 0.0 => Err(ParseError::DivZero), '/' => Ok(a / b), _ => unreachable!() } }
    fn show(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "(")?; self.l.show(f)?; write!(f, " {} ", self.op)?; self.r.show(f)?; write!(f, ")") }
}
impl fmt::Display for dyn Expr { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { self.show(f) } }
struct Parser { toks: Vec<Token>, pos: usize }
impl Parser {
    fn lex(s: &str) -> Result<Vec<Token>, ParseError> {
        let cs: Vec<char> = s.chars().collect(); let mut i = 0; let mut out = vec![];
        while i < cs.len() { let c = cs[i]; match c { ' ' => { i += 1; } '0'..='9' | '.' => { let st = i; while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') { i += 1; } out.push(Token::Num(cs[st..i].iter().collect::<String>().parse().unwrap())); } '+' | '-' | '*' | '/' => { out.push(Token::Op(c)); i += 1; } '(' => { out.push(Token::LParen); i += 1; } ')' => { out.push(Token::RParen); i += 1; } c if c.is_alphabetic() => { let st = i; while i < cs.len() && cs[i].is_alphanumeric() { i += 1; } out.push(Token::Ident(cs[st..i].iter().collect())); } _ => return Err(ParseError::UnexpectedChar(c, i)) } }
        Ok(out)
    }
    fn peek(&self) -> Option<&Token> { self.toks.get(self.pos) }
    fn next(&mut self) -> Option<Token> { let t = self.toks.get(self.pos).cloned(); self.pos += 1; t }
    fn expr(&mut self) -> Result<Box<dyn Expr>, ParseError> { let mut l = self.term()?; while let Some(Token::Op(c @ ('+' | '-'))) = self.peek() { let op = *c; self.next(); let r = self.term()?; l = Box::new(Bin { op, l, r }); } Ok(l) }
    fn term(&mut self) -> Result<Box<dyn Expr>, ParseError> { let mut l = self.atom()?; while let Some(Token::Op(c @ ('*' | '/'))) = self.peek() { let op = *c; self.next(); let r = self.atom()?; l = Box::new(Bin { op, l, r }); } Ok(l) }
    fn atom(&mut self) -> Result<Box<dyn Expr>, ParseError> { match self.next() { Some(Token::Num(n)) => Ok(Box::new(Num(n))), Some(Token::Ident(v)) => Ok(Box::new(Var(v))), Some(Token::LParen) => { let e = self.expr()?; match self.next() { Some(Token::RParen) => Ok(e), _ => Err(ParseError::UnexpectedEnd) } } _ => Err(ParseError::UnexpectedEnd) } }
}
fn run(s: &str, env: &HashMap<String, f64>) -> Result<(String, f64), Box<dyn std::error::Error>> { let toks = Parser::lex(s)?; let mut p = Parser { toks, pos: 0 }; let e = p.expr()?; Ok((e.to_string(), e.eval(env)?)) }
fn main() { let mut env = HashMap::new(); env.insert("x".to_string(), 4.0); for s in ["1 + 2 * 3", "(1 + x) / 2", "x / (x - 4)", "y + 1", "2 $ 3", "(1 + 2"] { match run(s, &env) { Ok((t, v)) => println!("{} = {}", t, v), Err(e) => println!("{} -> {}", s, e) } } }