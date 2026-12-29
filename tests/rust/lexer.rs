use std::iter::Peekable;
use std::str::CharIndices;

#[derive(Debug, PartialEq)]
enum Token<'a> {
    Ident(&'a str),
    Number(f64),
    Str(&'a str),
    Punct(char),
    Arrow,
    Keyword(&'a str),
}

#[derive(Debug)]
struct LexError {
    pos: usize,
    reason: &'static str,
}

struct Lexer<'a> {
    src: &'a str,
    chars: Peekable<CharIndices<'a>>,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, chars: src.char_indices().peekable() }
    }

    fn take_while(&mut self, start: usize, pred: impl Fn(char) -> bool) -> &'a str {
        while let Some(&(_, c)) = self.chars.peek() {
            if !pred(c) {
                break;
            }
            self.chars.next();
        }
        let end = self.chars.peek().map_or(self.src.len(), |&(i, _)| i);
        &self.src[start..end]
    }

    fn next_token(&mut self) -> Result<Option<Token<'a>>, LexError> {
        while self.chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
        let Some((pos, c)) = self.chars.next() else {
            return Ok(None);
        };
        let token = match c {
            c if c.is_alphabetic() || c == '_' => {
                match self.take_while(pos, |c| c.is_alphanumeric() || c == '_') {
                    w @ ("let" | "fn" | "return") => Token::Keyword(w),
                    w => Token::Ident(w),
                }
            }
            '0'..='9' => {
                let text = self.take_while(pos, |c| c.is_ascii_digit() || c == '.');
                let n = text.parse().map_err(|_| LexError { pos, reason: "bad number" })?;
                Token::Number(n)
            }
            '"' => {
                let body = self.take_while(pos + 1, |c| c != '"');
                if self.chars.next().is_none() {
                    return Err(LexError { pos, reason: "unterminated string" });
                }
                Token::Str(body)
            }
            '-' if self.chars.next_if(|&(_, c)| c == '>').is_some() => Token::Arrow,
            '+' | '-' | '*' | '/' | '=' | '(' | ')' | '{' | '}' | ';' | ':' | ',' => Token::Punct(c),
            _ => return Err(LexError { pos, reason: "unexpected character" }),
        };
        Ok(Some(token))
    }
}

fn main() {
    let sources = [
        "let area = 3.14 * r * r;",
        "fn greet(name: str) -> str { return \"hi \" + name; }",
        "let x = 1.2.3;",
        "let s = \"open",
        "a @ b",
    ];
    for src in sources {
        println!("> {src}");
        let mut lexer = Lexer::new(src);
        loop {
            match lexer.next_token() {
                Ok(Some(t)) => println!("    {t:?}"),
                Ok(None) => break,
                Err(e) => {
                    println!("    error at {}: {}", e.pos, e.reason);
                    break;
                }
            }
        }
    }
}
