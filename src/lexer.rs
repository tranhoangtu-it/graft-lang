//! Lexer. `//` comments are not tokens: they are attached to the next token so
//! the parser can hang them on the statement, function or block that follows.

use std::mem;

#[derive(Debug, Clone, PartialEq)]
pub enum T {
    Ident(String),
    Int(String),
    /// Decoded contents of a string literal.
    Str(String),
    Fn,
    Struct,
    Let,
    Mut,
    If,
    Else,
    While,
    Return,
    True,
    False,
    Uses,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Amp,
    Comma,
    Colon,
    Semi,
    Arrow,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Bang,
    Eof,
}

impl T {
    /// Source text of a fixed token; empty for identifiers, integers and EOF.
    fn text(&self) -> &'static str {
        match self {
            T::Fn => "fn",
            T::Struct => "struct",
            T::Let => "let",
            T::Mut => "mut",
            T::If => "if",
            T::Else => "else",
            T::While => "while",
            T::Return => "return",
            T::True => "true",
            T::False => "false",
            T::Uses => "uses",
            T::LParen => "(",
            T::RParen => ")",
            T::LBrace => "{",
            T::RBrace => "}",
            T::LBracket => "[",
            T::RBracket => "]",
            T::Amp => "&",
            T::Comma => ",",
            T::Colon => ":",
            T::Semi => ";",
            T::Arrow => "->",
            T::Plus => "+",
            T::Minus => "-",
            T::Star => "*",
            T::Slash => "/",
            T::Percent => "%",
            T::Assign => "=",
            T::EqEq => "==",
            T::NotEq => "!=",
            T::Lt => "<",
            T::Le => "<=",
            T::Gt => ">",
            T::Ge => ">=",
            T::AndAnd => "&&",
            T::OrOr => "||",
            T::Bang => "!",
            T::Ident(_) | T::Int(_) | T::Str(_) | T::Eof => "",
        }
    }

    pub fn describe(&self) -> String {
        match self {
            T::Ident(s) => format!("identifier `{s}`"),
            T::Int(s) => format!("integer `{s}`"),
            T::Str(_) => "a string literal".to_string(),
            T::Eof => "end of input".to_string(),
            other => format!("`{}`", other.text()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Token {
    pub t: T,
    pub start: u32,
    pub end: u32,
    /// Comment lines that appeared before this token (text after `//`, trimmed).
    pub comments: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SyntaxError {
    pub code: &'static str,
    pub msg: String,
    pub start: u32,
    pub end: u32,
}

/// Longest string literal, in bytes.
pub const MAX_TEXT_BYTES: usize = 65_536;

/// Reads the string literal whose opening quote is at `start`; returns its
/// decoded contents and the index just past the closing quote.
fn lex_string(src: &str, start: usize) -> Result<(String, usize), SyntaxError> {
    let fail = |msg: String, s: usize, e: usize| SyntaxError {
        code: "E0007",
        msg,
        start: s as u32,
        end: e as u32,
    };
    let mut out = String::new();
    let mut chars = src[start + 1..].char_indices();
    while let Some((off, c)) = chars.next() {
        let at = start + 1 + off;
        match c {
            '"' => return Ok((out, at + 1)),
            '\\' => {
                let Some((_, esc)) = chars.next() else { break };
                let bad = |what: &str| {
                    fail(
                        format!("{what} in a string literal; use \\n, \\t, \\r, \\0, \\\\, \\\" or \\xHH (HH below 80)"),
                        at,
                        at + 1 + esc.len_utf8(),
                    )
                };
                match esc {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    '0' => out.push('\0'),
                    '\\' => out.push('\\'),
                    '"' => out.push('"'),
                    'x' => {
                        let hex: String = chars.by_ref().take(2).map(|(_, h)| h).collect();
                        match u8::from_str_radix(&hex, 16) {
                            Ok(v) if hex.len() == 2 && v < 0x80 => out.push(char::from(v)),
                            _ => return Err(bad("invalid `\\x` escape")),
                        }
                    }
                    _ => return Err(bad(&format!("unknown escape `\\{esc}`"))),
                }
            }
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                return Err(fail(
                    "a string literal cannot contain a raw control character or line break; write it as an escape such as \\n".to_string(),
                    at,
                    at + c.len_utf8(),
                ))
            }
            c => out.push(c),
        }
        if out.len() > MAX_TEXT_BYTES {
            return Err(fail(
                format!("string literal is longer than {MAX_TEXT_BYTES} bytes"),
                start,
                at + c.len_utf8(),
            ));
        }
    }
    Err(fail(
        "string literal is not closed; expected a closing `\"`".to_string(),
        start,
        src.len().min(start + 1),
    ))
}

fn push(toks: &mut Vec<Token>, pending: &mut Vec<String>, t: T, s: usize, e: usize) {
    toks.push(Token {
        t,
        start: s as u32,
        end: e as u32,
        comments: mem::take(pending),
    });
}

pub fn lex(src: &str) -> Result<Vec<Token>, SyntaxError> {
    let b = src.as_bytes();
    let mut i = 0usize;
    let mut toks: Vec<Token> = Vec::with_capacity(b.len() / 3 + 1);
    let mut pending: Vec<String> = Vec::new();

    while i < b.len() {
        let c = b[i];
        match c {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'/' if b.get(i + 1) == Some(&b'/') => {
                let s = i + 2;
                let mut e = s;
                while e < b.len() && b[e] != b'\n' {
                    e += 1;
                }
                pending.push(src[s..e].trim().to_string());
                i = e;
            }
            b'"' => {
                let (text, end) = lex_string(src, i)?;
                push(&mut toks, &mut pending, T::Str(text), i, end);
                i = end;
            }
            b'0'..=b'9' => {
                let s = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                let text = &src[s..i];
                // i64::MIN magnitude (2^63) is allowed so that `-9223372036854775808` works.
                let value = match text.parse::<u64>() {
                    Ok(v) if v <= 1u64 << 63 => v,
                    _ => {
                        return Err(SyntaxError {
                            code: "E0003",
                            msg: format!("integer literal `{text}` is out of range for i64"),
                            start: s as u32,
                            end: i as u32,
                        })
                    }
                };
                if i < b.len() && (b[i].is_ascii_alphabetic() || b[i] == b'_') {
                    return Err(SyntaxError {
                        code: "E0001",
                        msg: format!("invalid number: `{text}` is followed by a letter"),
                        start: s as u32,
                        end: (i + 1) as u32,
                    });
                }
                // Canonical decimal text, so `007` and `7` are the same tree.
                push(&mut toks, &mut pending, T::Int(value.to_string()), s, i);
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                // `p.a.x` is one name: a variable followed by field names.
                while i + 1 < b.len()
                    && b[i] == b'.'
                    && (b[i + 1].is_ascii_alphabetic() || b[i + 1] == b'_')
                {
                    i += 1;
                    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                        i += 1;
                    }
                }
                let word = &src[s..i];
                let t = match word {
                    "fn" => T::Fn,
                    "struct" => T::Struct,
                    "let" => T::Let,
                    "mut" => T::Mut,
                    "if" => T::If,
                    "else" => T::Else,
                    "while" => T::While,
                    "return" => T::Return,
                    "true" => T::True,
                    "false" => T::False,
                    "uses" => T::Uses,
                    _ => T::Ident(word.to_string()),
                };
                push(&mut toks, &mut pending, t, s, i);
            }
            _ => {
                let (t, len) = match (c, b.get(i + 1).copied()) {
                    (b'-', Some(b'>')) => (T::Arrow, 2),
                    (b'=', Some(b'=')) => (T::EqEq, 2),
                    (b'!', Some(b'=')) => (T::NotEq, 2),
                    (b'<', Some(b'=')) => (T::Le, 2),
                    (b'>', Some(b'=')) => (T::Ge, 2),
                    (b'&', Some(b'&')) => (T::AndAnd, 2),
                    (b'|', Some(b'|')) => (T::OrOr, 2),
                    (b'(', _) => (T::LParen, 1),
                    (b')', _) => (T::RParen, 1),
                    (b'{', _) => (T::LBrace, 1),
                    (b'}', _) => (T::RBrace, 1),
                    (b'[', _) => (T::LBracket, 1),
                    (b']', _) => (T::RBracket, 1),
                    (b'&', _) => (T::Amp, 1),
                    (b',', _) => (T::Comma, 1),
                    (b':', _) => (T::Colon, 1),
                    (b';', _) => (T::Semi, 1),
                    (b'+', _) => (T::Plus, 1),
                    (b'-', _) => (T::Minus, 1),
                    (b'*', _) => (T::Star, 1),
                    (b'/', _) => (T::Slash, 1),
                    (b'%', _) => (T::Percent, 1),
                    (b'=', _) => (T::Assign, 1),
                    (b'!', _) => (T::Bang, 1),
                    (b'<', _) => (T::Lt, 1),
                    (b'>', _) => (T::Gt, 1),
                    _ => {
                        let ch = src[i..].chars().next().unwrap_or('?');
                        return Err(SyntaxError {
                            code: "E0001",
                            msg: format!("unexpected character `{ch}`"),
                            start: i as u32,
                            end: (i + ch.len_utf8()) as u32,
                        });
                    }
                };
                push(&mut toks, &mut pending, t, i, i + len);
                i += len;
            }
        }
    }
    push(&mut toks, &mut pending, T::Eof, b.len(), b.len());
    Ok(toks)
}
