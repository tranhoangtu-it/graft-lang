mod token {
    #[derive(Debug, Clone, PartialEq)]
    pub enum Token {
        Num(f64),
        Plus,
        Minus,
        Star,
        Slash,
        Open,
        Close,
    }
    use Token::*;
    pub fn lex(s: &str) -> Result<Vec<Token>, String> {
        let mut out = Vec::new();
        let cs: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < cs.len() {
            let c = cs[i];
            match c {
                ' ' => {
                    i += 1;
                }
                '+' => {
                    out.push(Plus);
                    i += 1;
                }
                '-' => {
                    out.push(Minus);
                    i += 1;
                }
                '*' => {
                    out.push(Star);
                    i += 1;
                }
                '/' => {
                    out.push(Slash);
                    i += 1;
                }
                '(' => {
                    out.push(Open);
                    i += 1;
                }
                ')' => {
                    out.push(Close);
                    i += 1;
                }
                '0'..='9' | '.' => {
                    let start = i;
                    while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                        i += 1;
                    }
                    let t: String = cs[start..i].iter().collect();
                    out.push(Num(t.parse().map_err(|_| format!("bad {t}"))?));
                }
                other => return Err(format!("unexpected {other}")),
            }
        }
        Ok(out)
    }
}
mod parser {
    use crate::token::Token;
    pub struct Parser {
        toks: Vec<Token>,
        pos: usize,
    }
    impl Parser {
        pub fn new(toks: Vec<Token>) -> Self {
            Parser { toks, pos: 0 }
        }
        fn peek(&self) -> Option<&Token> {
            self.toks.get(self.pos)
        }
        fn next(&mut self) -> Option<Token> {
            let t = self.toks.get(self.pos).cloned();
            self.pos += 1;
            t
        }
        pub fn expr(&mut self) -> Result<f64, String> {
            let mut v = self.term()?;
            while let Some(t) = self.peek() {
                match t {
                    Token::Plus => {
                        self.next();
                        v += self.term()?;
                    }
                    Token::Minus => {
                        self.next();
                        v -= self.term()?;
                    }
                    _ => break,
                }
            }
            Ok(v)
        }
        fn term(&mut self) -> Result<f64, String> {
            let mut v = self.atom()?;
            loop {
                match self.peek() {
                    Some(Token::Star) => {
                        self.next();
                        v *= self.atom()?;
                    }
                    Some(Token::Slash) => {
                        self.next();
                        v /= self.atom()?;
                    }
                    _ => return Ok(v),
                }
            }
        }
        fn atom(&mut self) -> Result<f64, String> {
            match self.next() {
                Some(Token::Num(n)) => Ok(n),
                Some(Token::Open) => {
                    let v = self.expr()?;
                    match self.next() {
                        Some(Token::Close) => Ok(v),
                        t => Err(format!("expected ) got {:?}", t)),
                    }
                }
                Some(Token::Minus) => Ok(-self.atom()?),
                t => Err(format!("unexpected {:?}", t)),
            }
        }
    }
}
fn eval(s: &str) -> Result<f64, String> {
    let toks = token::lex(s)?;
    parser::Parser::new(toks).expr()
}
fn main() {
    for s in ["1 + 2 * 3", "(1 + 2) * 3", "8 / 4 - -1", "2 * (3", "2 $ 3"] {
        match eval(s) {
            Ok(v) => println!("{s} = {v}"),
            Err(e) => println!("{s}: {e}"),
        }
    }
}
