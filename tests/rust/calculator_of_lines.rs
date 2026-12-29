use std::collections::HashMap;
use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Assign,
}

struct Lexer<'a> {
    chars: Peekable<Chars<'a>>,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a str) -> Self {
        Lexer { chars: input.chars().peekable() }
    }

    fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();
        while let Some(&c) = self.chars.peek() {
            match c {
                ' ' | '\t' => {
                    self.chars.next();
                }
                '0'..='9' | '.' => {
                    let mut s = String::new();
                    while let Some(&d) = self.chars.peek() {
                        if d.is_ascii_digit() || d == '.' {
                            s.push(d);
                            self.chars.next();
                        } else {
                            break;
                        }
                    }
                    tokens.push(Token::Number(s.parse().map_err(|_| format!("bad number: {}", s))?));
                }
                c if c.is_alphabetic() || c == '_' => {
                    let mut s = String::new();
                    while let Some(&d) = self.chars.peek() {
                        if d.is_alphanumeric() || d == '_' {
                            s.push(d);
                            self.chars.next();
                        } else {
                            break;
                        }
                    }
                    tokens.push(Token::Ident(s));
                }
                '+' => { tokens.push(Token::Plus); self.chars.next(); }
                '-' => { tokens.push(Token::Minus); self.chars.next(); }
                '*' => { tokens.push(Token::Star); self.chars.next(); }
                '/' => { tokens.push(Token::Slash); self.chars.next(); }
                '^' => { tokens.push(Token::Caret); self.chars.next(); }
                '(' => { tokens.push(Token::LParen); self.chars.next(); }
                ')' => { tokens.push(Token::RParen); self.chars.next(); }
                '=' => { tokens.push(Token::Assign); self.chars.next(); }
                other => return Err(format!("unexpected character: {:?}", other)),
            }
        }
        Ok(tokens)
    }
}

#[derive(Debug, Clone)]
enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Bin { op: char, left: Box<Expr>, right: Box<Expr> },
    Assign(String, Box<Expr>),
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self { Parser { tokens, pos: 0 } }
    fn peek(&self) -> Option<&Token> { self.tokens.get(self.pos) }
    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        self.pos += 1;
        t
    }
    fn statement(&mut self) -> Result<Expr, String> {
        if let (Some(Token::Ident(name)), Some(Token::Assign)) = (self.tokens.get(0), self.tokens.get(1)) {
            let name = name.clone();
            self.pos = 2;
            let value = self.expr()?;
            return Ok(Expr::Assign(name, Box::new(value)));
        }
        let e = self.expr()?;
        if self.pos < self.tokens.len() {
            return Err(format!("unexpected token {:?}", self.tokens[self.pos]));
        }
        Ok(e)
    }
    fn expr(&mut self) -> Result<Expr, String> {
        let mut left = self.term()?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Token::Plus => '+',
                Token::Minus => '-',
                _ => break,
            };
            self.next();
            let right = self.term()?;
            left = Expr::Bin { op, left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }
    fn term(&mut self) -> Result<Expr, String> {
        let mut left = self.factor()?;
        loop {
            let op = match self.peek() {
                Some(Token::Star) => '*',
                Some(Token::Slash) => '/',
                _ => return Ok(left),
            };
            self.next();
            let right = self.factor()?;
            left = Expr::Bin { op, left: Box::new(left), right: Box::new(right) };
        }
    }
    fn factor(&mut self) -> Result<Expr, String> {
        let base = self.unary()?;
        if self.peek() == Some(&Token::Caret) {
            self.next();
            let exp = self.factor()?;
            return Ok(Expr::Bin { op: '^', left: Box::new(base), right: Box::new(exp) });
        }
        Ok(base)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Token::Number(n)) => Ok(Expr::Num(n)),
            Some(Token::Ident(s)) => Ok(Expr::Var(s)),
            Some(Token::Minus) => Ok(Expr::Neg(Box::new(self.unary()?))),
            Some(Token::LParen) => {
                let e = self.expr()?;
                match self.next() {
                    Some(Token::RParen) => Ok(e),
                    other => Err(format!("expected ')', got {:?}", other)),
                }
            }
            Some(t) => Err(format!("unexpected token {:?}", t)),
            None => Err("unexpected end".to_string()),
        }
    }
}

fn eval(e: &Expr, env: &mut HashMap<String, f64>) -> Result<f64, String> {
    Ok(match e {
        Expr::Num(n) => *n,
        Expr::Var(v) => *env.get(v).ok_or_else(|| format!("undefined variable: {}", v))?,
        Expr::Neg(e) => -eval(e, env)?,
        Expr::Bin { op, left, right } => {
            let l = eval(left, env)?;
            let r = eval(right, env)?;
            match op {
                '+' => l + r,
                '-' => l - r,
                '*' => l * r,
                '/' => {
                    if r == 0.0 { return Err("division by zero".into()); }
                    l / r
                }
                '^' => l.powf(r),
                _ => unreachable!(),
            }
        }
        Expr::Assign(name, value) => {
            let v = eval(value, env)?;
            env.insert(name.clone(), v);
            v
        }
    })
}

fn run(line: &str, env: &mut HashMap<String, f64>) -> Result<f64, String> {
    let tokens = Lexer::new(line).tokenize()?;
    let mut parser = Parser::new(tokens);
    let e = parser.statement()?;
    eval(&e, env)
}

fn main() {
    let mut env = HashMap::new();
    env.insert("pi".to_string(), 3.14159);
    for line in ["x = 3 + 4 * 2", "x * (2 - 5)", "-x ^ 2", "2 ^ 3 ^ 2", "y", "1 / 0", "2 $ 3", "(1 + 2", "pi * 2", "1.5.2"] {
        match run(line, &mut env) {
            Ok(v) => println!("{} => {}", line, v),
            Err(e) => println!("{} => error: {}", line, e),
        }
    }
    let toks = Lexer::new("a + 1").tokenize().unwrap();
    println!("{:?}", toks);
    println!("{:#?}", Parser::new(toks).statement().unwrap());
}
