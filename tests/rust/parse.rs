// A calculator with a tokenizer, a parser by recursive descent and an evaluator.
use std::collections::HashMap;
use std::fmt;
use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Name(String),
    Op(char),
    Open,
    Close,
}

#[derive(Debug, Clone)]
enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Bin(Box<Expr>, char, Box<Expr>),
}

fn number(chars: &mut Peekable<Chars>) -> f64 {
    let mut text = String::new();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() || c == '.' {
            text.push(c);
            chars.next();
        } else {
            break;
        }
    }
    text.parse().unwrap()
}

fn tokens(src: &str) -> Result<Vec<Token>, String> {
    let mut out = Vec::new();
    let mut chars = src.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            ' ' => {
                chars.next();
            }
            '0'..='9' => out.push(Token::Num(number(&mut chars))),
            '+' | '-' | '*' | '/' => {
                out.push(Token::Op(c));
                chars.next();
            }
            '(' => {
                chars.next();
                out.push(Token::Open);
            }
            ')' => {
                chars.next();
                out.push(Token::Close);
            }
            c if c.is_alphabetic() => {
                let mut name = String::new();
                while let Some(&c) = chars.peek() {
                    if !c.is_alphanumeric() {
                        break;
                    }
                    name.push(c);
                    chars.next();
                }
                out.push(Token::Name(name));
            }
            other => return Err(format!("unexpected '{}'", other)),
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

fn peek(p: &Parser) -> Option<Token> {
    p.tokens.get(p.pos).cloned()
}

fn factor(p: &mut Parser) -> Result<Expr, String> {
    let token = peek(p).ok_or("unexpected end".to_string())?;
    p.pos += 1;
    match token {
        Token::Num(n) => Ok(Expr::Num(n)),
        Token::Name(name) => Ok(Expr::Var(name)),
        Token::Op('-') => Ok(Expr::Neg(Box::new(factor(p)?))),
        Token::Open => {
            let inner = expr(p, 0)?;
            if peek(p) != Some(Token::Close) {
                return Err("expected )".to_string());
            }
            p.pos += 1;
            Ok(inner)
        }
        other => Err(format!("unexpected {:?}", other)),
    }
}

fn strength(op: char) -> u8 {
    match op {
        '+' | '-' => 1,
        _ => 2,
    }
}

fn expr(p: &mut Parser, min: u8) -> Result<Expr, String> {
    let mut left = factor(p)?;
    while let Some(Token::Op(op)) = peek(p) {
        let own = strength(op);
        if own <= min {
            break;
        }
        p.pos += 1;
        let right = expr(p, own)?;
        left = Expr::Bin(Box::new(left), op, Box::new(right));
    }
    Ok(left)
}

fn eval(e: &Expr, vars: &HashMap<String, f64>) -> Result<f64, String> {
    Ok(match e {
        Expr::Num(n) => *n,
        Expr::Var(name) => match vars.get(name) {
            Some(v) => *v,
            None => return Err(format!("unknown variable {name}")),
        },
        Expr::Neg(e) => -eval(e, vars)?,
        Expr::Bin(a, op, b) => {
            let (x, y) = (eval(a, vars)?, eval(b, vars)?);
            match op {
                '+' => x + y,
                '-' => x - y,
                '*' => x * y,
                '/' if y == 0.0 => return Err("division by zero".into()),
                '/' => x / y,
                _ => unreachable!(),
            }
        }
    })
}

fn run(src: &str, vars: &HashMap<String, f64>) -> Result<f64, String> {
    let tokens = tokens(src)?;
    let mut p = Parser { tokens, pos: 0 };
    let e = expr(&mut p, 0)?;
    if p.pos != p.tokens.len() {
        return Err("something after the end".to_string());
    }
    eval(&e, vars)
}

fn main() {
    let mut vars = HashMap::new();
    vars.insert("x".to_string(), 3.0);
    vars.insert(String::from("half"), 0.5);
    for src in ["1 + 2 * 3", "(1 + 2) * 3", "-x * 2 - 1", "2 * (half + x)", "7 / (3 - x)", "1 + ", "4 $ 4", "(1 + 2", "1 2", "y + 1", "8 / 4 / 2", "2.5*4"] {
        match run(src, &vars) {
            Ok(v) => println!("{src} = {v}"),
            Err(why) => println!("{src}: error: {why}"),
        }
    }
    println!("{:?}", tokens("a1+(2)"));
}
