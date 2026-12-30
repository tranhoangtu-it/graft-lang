//! Lexer. `//` comments are not tokens: they are attached to the next token so
//! the parser can hang them on the statement, function or block they belong to.

use std::mem;

/// The tokens spelled one way only, with their text.
macro_rules! fixed_tokens {
    ($($name:ident $text:literal)*) => {
        #[derive(Debug, Clone, PartialEq)]
        pub enum T {
            /// A name; `p.a.x` and `json::parse` are one name.
            Ident(String),
            /// Canonical spelling: decimal, or `0x` and lower-case digits.
            Int(String),
            /// The shortest spelling that reads back as the same number.
            Float(String),
            /// The character between the quotes.
            Char(String),
            /// Decoded contents of a string literal.
            Str(String),
            /// The same for one with an escaped brace, in which braces are only braces.
            Plain(String),
            /// A whole number with the name of its type behind it, if that is not `i64`.
            Typed(Box<(String, &'static str)>),
            /// `b"text"`: the bytes of a text.
            Bytes(String),
            /// `b"\xFF\x00"`: bytes that are no text.
            Raw(Vec<u8>),
            /// The name of a loop or a lifetime, without its `'`.
            Label(String),
            $($name,)*
            Eof,
        }

        impl T {
            /// Source text of a fixed token; empty for the others.
            fn text(&self) -> &'static str {
                match self {
                    $(T::$name => $text,)*
                    _ => "",
                }
            }
        }
    };
}

fixed_tokens! {
    Fn "fn" Struct "struct" Enum "enum" Const "const" Let "let" Mut "mut"
    If "if" Else "else" While "while" For "for" In "in" Match "match"
    Break "break" Continue "continue" Return "return"
    True "true" False "false"
    LParen "(" RParen ")" LBrace "{" RBrace "}" LBracket "[" RBracket "]"
    Hash "#" At "@" Comma "," Colon ":" Semi ";" Dot "." DotDot ".." DotDotEq "..=" Question "?"
    Arrow "->" FatArrow "=>"
    Plus "+" Minus "-" Star "*" Slash "/" Percent "%"
    Amp "&" Pipe "|" Caret "^" Shl "<<" Shr ">>"
    Assign "=" PlusEq "+=" MinusEq "-=" StarEq "*=" SlashEq "/=" PercentEq "%="
    AmpEq "&=" PipeEq "|=" CaretEq "^=" ShlEq "<<=" ShrEq ">>="
    EqEq "==" NotEq "!=" Lt "<" Le "<=" Gt ">" Ge ">="
    AndAnd "&&" OrOr "||" Bang "!"
}

impl T {
    fn keyword(word: &str) -> Option<T> {
        Some(match word {
            "fn" => T::Fn,
            "struct" => T::Struct,
            "enum" => T::Enum,
            "const" => T::Const,
            "let" => T::Let,
            "mut" => T::Mut,
            "if" => T::If,
            "else" => T::Else,
            "while" => T::While,
            "for" => T::For,
            "in" => T::In,
            "match" => T::Match,
            "break" => T::Break,
            "continue" => T::Continue,
            "return" => T::Return,
            "true" => T::True,
            "false" => T::False,
            _ => return None,
        })
    }

    /// The longest punctuation at the start of `b`.
    fn punctuation(b: &[u8]) -> Option<T> {
        let at = |i: usize| b.get(i).copied().unwrap_or(0);
        Some(match (at(0), at(1), at(2)) {
            (b'.', b'.', b'=') => T::DotDotEq,
            (b'<', b'<', b'=') => T::ShlEq,
            (b'>', b'>', b'=') => T::ShrEq,
            (b'-', b'>', _) => T::Arrow,
            (b'=', b'>', _) => T::FatArrow,
            (b'=', b'=', _) => T::EqEq,
            (b'!', b'=', _) => T::NotEq,
            (b'<', b'=', _) => T::Le,
            (b'>', b'=', _) => T::Ge,
            (b'&', b'&', _) => T::AndAnd,
            (b'|', b'|', _) => T::OrOr,
            (b'.', b'.', _) => T::DotDot,
            (b'<', b'<', _) => T::Shl,
            (b'>', b'>', _) => T::Shr,
            (b'+', b'=', _) => T::PlusEq,
            (b'-', b'=', _) => T::MinusEq,
            (b'*', b'=', _) => T::StarEq,
            (b'/', b'=', _) => T::SlashEq,
            (b'%', b'=', _) => T::PercentEq,
            (b'&', b'=', _) => T::AmpEq,
            (b'|', b'=', _) => T::PipeEq,
            (b'^', b'=', _) => T::CaretEq,
            (b'(', ..) => T::LParen,
            (b')', ..) => T::RParen,
            (b'{', ..) => T::LBrace,
            (b'}', ..) => T::RBrace,
            (b'[', ..) => T::LBracket,
            (b']', ..) => T::RBracket,
            (b'#', ..) => T::Hash,
            (b'@', ..) => T::At,
            (b',', ..) => T::Comma,
            (b':', ..) => T::Colon,
            (b';', ..) => T::Semi,
            (b'.', ..) => T::Dot,
            (b'?', ..) => T::Question,
            (b'+', ..) => T::Plus,
            (b'-', ..) => T::Minus,
            (b'*', ..) => T::Star,
            (b'/', ..) => T::Slash,
            (b'%', ..) => T::Percent,
            (b'&', ..) => T::Amp,
            (b'|', ..) => T::Pipe,
            (b'^', ..) => T::Caret,
            (b'=', ..) => T::Assign,
            (b'<', ..) => T::Lt,
            (b'>', ..) => T::Gt,
            (b'!', ..) => T::Bang,
            _ => return None,
        })
    }

    pub fn describe(&self) -> String {
        match self {
            T::Ident(s) => format!("identifier `{s}`"),
            T::Int(s) | T::Float(s) => format!("number `{s}`"),
            T::Typed(n) => format!("number `{}`", n.0),
            T::Char(s) => format!("character `{}`", s.escape_debug()),
            T::Str(_) | T::Plain(_) | T::Bytes(_) | T::Raw(_) => "a string literal".to_string(),
            T::Label(s) => format!("label `'{s}`"),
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
    /// The comments between the token before and this one.
    pub comments: Vec<Comment>,
}

/// One comment line.
#[derive(Debug, Clone, PartialEq)]
pub struct Comment {
    /// What stands after `//`, without the space there.
    pub text: String,
    /// Whether it ends a line that something else starts.
    pub trails: bool,
    /// Whether an empty line comes after it.
    pub spaced: bool,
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

/// Whether the source of a literal has a `\{` or a `\}`.
fn has_escaped_brace(source: &str) -> bool {
    let mut bytes = source.bytes();
    while let Some(b) = bytes.next() {
        if b == b'\\' && matches!(bytes.next(), Some(b'{' | b'}')) {
            return true;
        }
    }
    false
}

/// The bytes of a literal such as `b"\xFF\x00"` after its opening quote, and where it ends. `None`
/// if they are the text that stands there, which is the usual case.
fn bytes_of(text: &str) -> Option<(Vec<u8>, usize)> {
    let raw = text.as_bytes();
    let mut out = Vec::new();
    let mut is_other = false;
    let mut at = 0;
    loop {
        match *raw.get(at)? {
            b'"' => return is_other.then_some((out, at + 1)),
            b'\\' if raw.get(at + 1) == Some(&b'x') => {
                let byte = u8::from_str_radix(text.get(at + 2..at + 4)?, 16).ok()?;
                is_other |= byte >= 0x80;
                out.push(byte);
                at += 4;
                continue;
            }
            b'\\' => {
                at += 1;
                out.push(match *raw.get(at)? {
                    b'n' => b'\n',
                    b't' => b'\t',
                    b'r' => b'\r',
                    b'0' => 0,
                    // A break in the literal, which says nothing about its bytes.
                    b'\n' | b'\r' => return None,
                    other => other,
                });
            }
            byte => out.push(byte),
        }
        at += 1;
    }
}

/// Reads a string or character literal whose opening quote is at `start`; returns
/// its decoded contents and the index just past the closing quote.
pub(crate) fn lex_quoted(src: &str, start: usize) -> Result<(String, usize), SyntaxError> {
    let quote = if src[start..].starts_with('"') {
        '"'
    } else {
        '\''
    };
    let what = if quote == '"' {
        "string literal"
    } else {
        "character literal"
    };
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
            c if c == quote => return Ok((out, at + 1)),
            '\\' => {
                let Some((_, esc)) = chars.next() else { break };
                let bad = |problem: &str| {
                    fail(
                        format!("{problem} in a {what}; use \\n, \\t, \\r, \\0, \\\\, \\\", \\', \\{{, \\xHH (HH below 80) or \\u{{HEX}}"),
                        at,
                        at + 1 + esc.len_utf8(),
                    )
                };
                match esc {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    '0' => out.push('\0'),
                    '\\' | '"' | '\'' | '{' | '}' => out.push(esc),
                    // The text goes on with the first letter of the next line.
                    '\n' | '\r' if quote == '"' => {
                        let rest = chars.as_str();
                        for _ in 0..rest.chars().take_while(|c| c.is_whitespace()).count() {
                            chars.next();
                        }
                    }
                    'x' => {
                        let hex: String = chars.by_ref().take(2).map(|(_, h)| h).collect();
                        match u8::from_str_radix(&hex, 16) {
                            Ok(v) if hex.len() == 2 && v < 0x80 => out.push(char::from(v)),
                            _ => return Err(bad("invalid `\\x` escape")),
                        }
                    }
                    'u' => {
                        let braced: String =
                            chars.by_ref().map(|(_, h)| h).take_while(|h| *h != '}').collect();
                        let decoded = braced
                            .strip_prefix('{')
                            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                            .and_then(char::from_u32);
                        match decoded {
                            Some(c) => out.push(c),
                            None => return Err(bad("invalid `\\u` escape")),
                        }
                    }
                    _ => return Err(bad(&format!("unknown escape `\\{esc}`"))),
                }
            }
            // A text can go over several lines.
            '\n' | '\t' if quote == '"' => out.push(c),
            '\r' if quote == '"' && src[at..].starts_with("\r\n") => {}
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                return Err(fail(
                    format!("a {what} cannot contain a raw control character or line break; write it as an escape such as \\n"),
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
        format!("{what} is not closed; expected a closing `{quote}`"),
        start,
        src.len().min(start + 1),
    ))
}

/// `r"text"` and `r#"text"#` at the start of `src`: the text, in which nothing is an escape,
/// and how many bytes it all takes.
pub(crate) fn raw_text(src: &str) -> Option<(String, usize)> {
    let rest = src.strip_prefix('r')?;
    let marks = rest.bytes().take_while(|b| *b == b'#').count();
    let inside = rest[marks..].strip_prefix('"')?;
    let end = format!("\"{}", "#".repeat(marks));
    let len = inside.find(&end)?;
    let text = inside[..len].replace("\r\n", "\n");
    Some((text, 1 + marks + 1 + len + end.len()))
}

/// The types of whole numbers in Rust.
const INTEGERS: [&str; 12] = [
    "i64", "usize", "u64", "i32", "u32", "u8", "isize", "i8", "i16", "u16", "i128", "u128",
];

/// The greatest number that can have this suffix. Of a type with a sign that is one more than it
/// has room for, which only its negative is.
fn most_of(suffix: Option<&str>) -> u128 {
    match suffix {
        Some("u128") | None => u128::MAX,
        Some("i128") => 1 << 127,
        Some("u8") => u128::from(u8::MAX),
        Some("u16") => u128::from(u16::MAX),
        Some("u32") => u128::from(u32::MAX),
        Some("i8") => 1 << 7,
        Some("i16") => 1 << 15,
        Some("i32") => 1 << 31,
        _ => u128::from(u64::MAX),
    }
}

fn too_large(number: &str) -> String {
    format!("`{number}` is out of range for its type")
}

/// Whether something is read in the text of which its place says the type: `text.parse()`, or
/// `text.parse::<T>()` in a function for any type.
pub(crate) fn asks_for_kinds(src: &str) -> bool {
    [".parse", ".try_into"].iter().any(|function| {
        src.match_indices(function).any(|(at, _)| {
            let after = &src[at + function.len()..];
            let of_type = after.strip_prefix("::<");
            after.starts_with("()") || of_type.is_some_and(|t| t.starts_with(char::is_uppercase))
        })
    })
}

/// A number with the type written behind it. That it is an `i64` need not be said, except beside
/// a value that takes its type from what it meets: `text.parse().unwrap_or(0i64)`.
fn whole(src: &str, digits: String, of_type: Option<&'static str>) -> T {
    let is_usual = |name: &str| matches!(name, "i64" | "isize");
    // Only the negative of the last one is an `i64`, which the parser looks for.
    let is_asked = || digits != "9223372036854775808" && asks_for_kinds(src);
    match of_type {
        Some(name) if !is_usual(name) || is_asked() => T::Typed(Box::new((digits, name))),
        _ => T::Int(digits),
    }
}

/// Where the next token starts at or after `at`, past spaces and `//` comments.
fn next_token(src: &str, at: usize) -> usize {
    let mut rest = &src[at..];
    loop {
        rest = rest.trim_start();
        match rest.strip_prefix("//") {
            Some(comment) => rest = comment.find('\n').map_or("", |i| &comment[i..]),
            None => return src.len() - rest.len(),
        }
    }
}

/// Where the name ends that starts with the `'` at `start`, if it is that of a loop or a
/// lifetime in Rust: `'outer: loop`, `break 'outer;`, `&'a str`, `<'a>`. `last` is the token
/// before it.
fn label_end(src: &str, start: usize, last: Option<&T>) -> Option<usize> {
    let is_part = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
    let after = &src.as_bytes()[start + 1..];
    let size = after.iter().take_while(|b| is_part(b)).count();
    if size == 0 || after.get(size) == Some(&b'\'') {
        return None;
    }
    let end = start + 1 + size;
    let follows = matches!(
        last,
        Some(T::Break | T::Continue | T::Amp | T::Lt | T::Comma | T::Plus)
    );
    (follows || src[next_token(src, end)..].starts_with(':')).then_some(end)
}

/// A character literal: exactly one character.
fn lex_char(src: &str, start: usize) -> Result<(String, usize), SyntaxError> {
    let (text, end) = lex_quoted(src, start)?;
    if text.chars().count() == 1 {
        return Ok((text, end));
    }
    Err(SyntaxError {
        code: "E0007",
        msg: "a character literal holds exactly one character; write text with double quotes"
            .to_string(),
        start: start as u32,
        end: end as u32,
    })
}

/// Reads the byte whose opening quote is at `start`, as in `b'a'`; returns it and the index just
/// past the closing quote. `\xHH` says any byte there, where a character stops below 80.
fn lex_byte(src: &str, start: usize) -> Result<(u8, usize), SyntaxError> {
    let written = src.get(start + 1..start + 6);
    let hex = written.filter(|t| t.starts_with("\\x") && t.ends_with('\''));
    if let Some(byte) = hex.and_then(|t| u8::from_str_radix(&t[2..4], 16).ok()) {
        return Ok((byte, start + 6));
    }
    let (text, end) = lex_char(src, start)?;
    let byte = text.chars().next().and_then(|c| u8::try_from(c).ok());
    match byte.filter(u8::is_ascii) {
        Some(byte) => Ok((byte, end)),
        None => Err(SyntaxError {
            code: "E0007",
            msg: "a byte is one character of ASCII, or `\\xHH`; any other character takes more than one byte".to_string(),
            start: start as u32,
            end: end as u32,
        }),
    }
}

/// Whether the point at `at` ends a number, as in `vec![1., 2.]`: no digit, name or other point
/// follows. A function that is called for the number can stand in the next line.
fn ends_in_point(b: &[u8], at: usize) -> bool {
    if b.get(at) != Some(&b'.') {
        return false;
    }
    let mut next = at + 1;
    loop {
        match b.get(next) {
            Some(c) if c.is_ascii_whitespace() => next += 1,
            Some(b'/') if b.get(next + 1) == Some(&b'/') => {
                next += b[next..].iter().take_while(|c| **c != b'\n').count();
            }
            Some(c) => {
                return !(c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.') || *c >= 0x80)
            }
            None => return true,
        }
    }
}
/// Reads the number at `start`; returns its token and the index just past it.
/// Underscores may separate digits.
fn lex_number(src: &str, start: usize) -> Result<(T, usize), SyntaxError> {
    let b = src.as_bytes();
    let fail = |code: &'static str, msg: String, end: usize| SyntaxError {
        code,
        msg,
        start: start as u32,
        end: end as u32,
    };
    let digits = |mut i: usize, ok: fn(u8) -> bool| {
        while i < b.len() && (ok(b[i]) || b[i] == b'_') {
            i += 1;
        }
        i
    };
    let radix = match b.get(start + 1) {
        Some(b'x' | b'X') if b[start] == b'0' => 16,
        Some(b'b' | b'B') if b[start] == b'0' => 2,
        Some(b'o') if b[start] == b'0' => 8,
        _ => 10,
    };
    if radix != 10 {
        let end = digits(start + 2, |c| c.is_ascii_alphanumeric());
        let text = src[start + 2..end].replace('_', "");
        // `0xFFu64`: no digit is called `u` or `i`.
        let from = text.find(['u', 'i']).unwrap_or(text.len());
        let suffix = INTEGERS.into_iter().find(|t| *t == &text[from..]);
        let text = match suffix {
            Some(_) => text[..from].to_string(),
            None => text,
        };
        let most = most_of(suffix);
        return match u128::from_str_radix(&text, radix) {
            Ok(v) if v <= most => Ok((whole(src, format!("0x{v:x}"), suffix), end)),
            Ok(_) => Err(fail("E0003", too_large(&src[start..end]), end)),
            Err(_) => Err(fail(
                "E0003",
                format!(
                    "`{}` is not a number of up to 128 bits in base {radix}",
                    &src[start..end]
                ),
                end,
            )),
        };
    }
    let mut end = digits(start, |c| c.is_ascii_digit());
    let mut float = false;
    if b.get(end) == Some(&b'.') && b.get(end + 1).is_some_and(u8::is_ascii_digit) {
        float = true;
        end = digits(end + 1, |c| c.is_ascii_digit());
    } else if ends_in_point(b, end) {
        float = true;
        end += 1;
    }
    if matches!(b.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(b.get(end + 1), Some(b'+' | b'-')));
        if b.get(end + 1 + sign).is_some_and(u8::is_ascii_digit) {
            float = true;
            end = digits(end + 1 + sign, |c| c.is_ascii_digit());
        }
    }
    let mut text = src[start..end].replace('_', "");
    if text.ends_with('.') {
        text.push('0');
    }
    // `10i64`, `0usize`, `1.0f64`: the type of a number is plain to see from what it is for.
    let suffix = INTEGERS.into_iter().chain(["f64", "f32"]).find(|s| {
        let rest = &b[end..];
        rest.starts_with(s.as_bytes())
            && !rest[s.len()..]
                .first()
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
    });
    if let Some(suffix) = suffix {
        float |= suffix.starts_with('f');
        end += suffix.len();
    }
    if b.get(end)
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
    {
        return Err(fail(
            "E0001",
            format!("invalid number: `{text}` is followed by a letter"),
            end + 1,
        ));
    }
    if float {
        return match text.parse::<f64>() {
            Ok(v) if v.is_finite() && suffix == Some("f32") => {
                Ok((T::Typed(Box::new((format!("{v:?}"), "f32"))), end))
            }
            Ok(v) if v.is_finite() => Ok((T::Float(format!("{v:?}")), end)),
            _ => Err(fail(
                "E0003",
                format!("number `{text}` is out of range for f64"),
                end,
            )),
        };
    }
    // i64::MIN magnitude (2^63) is allowed so that `-9223372036854775808` works.
    if suffix.is_some() && crate::ast::wide_value(&text).is_none_or(|v| v > most_of(suffix)) {
        return Err(fail("E0003", too_large(&src[start..end]), end));
    }
    if let (Some("u128" | "i128"), Some(v)) = (suffix, crate::ast::wide_value(&text)) {
        return Ok((whole(src, v.to_string(), suffix), end));
    }
    Ok((
        match text.parse::<u64>() {
            // Canonical decimal text, so `007` and `7` are the same tree. The magnitude of
            // the smallest `i64` is allowed so that its negative works.
            Ok(v) if v <= 1u64 << 63 => whole(src, v.to_string(), suffix),
            // One that only a `u64` has room for, as the bits it is made of.
            Ok(v) => whole(src, format!("0x{v:x}"), Some("u64")),
            // One with a word more, or of any size.
            Err(_) if crate::ast::wide_value(&text).is_some() => T::Int(text),
            Err(_) => whole(src, text, Some("big")),
        },
        end,
    ))
}

/// The index just past the keyword or the name at `start`: letters, digits and `_`,
/// in a name with `.` or `::` between parts, so `p.a.x`, `pair.0` and `json::parse` are
/// one name each.
fn word_end(src: &str, start: usize) -> usize {
    let b = src.as_bytes();
    let starts_word = |i: usize| {
        b.get(i)
            .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
    };
    let mut i = start;
    loop {
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
            i += 1;
        }
        if T::keyword(&src[start..i]).is_some() {
            return i;
        }
        let is_number = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
        if b.get(i) == Some(&b'.') && (starts_word(i + 1) || is_number(i + 1)) {
            i += 1;
        } else if b[i..].starts_with(b"::") && starts_word(i + 2) {
            i += 2;
        } else {
            return i;
        }
    }
}

/// What a comment says, without the marks of a documentation comment. Spaces past the
/// first one are part of it, as in an example.
fn comment_text(after_slashes: &str) -> String {
    let text = after_slashes.trim_start_matches('/');
    let text = text.strip_prefix("! ").unwrap_or(text);
    text.strip_prefix(' ')
        .unwrap_or(text)
        .trim_end()
        .to_string()
}

/// The index just past the `*/` that closes the `/*` at `start`; they can be nested.
pub(crate) fn block_comment_end(src: &str, start: usize) -> Result<usize, SyntaxError> {
    let b = src.as_bytes();
    let mut open = 0;
    let mut i = start;
    while i + 1 < b.len() {
        match &b[i..i + 2] {
            b"/*" => open += 1,
            b"*/" if open == 1 => return Ok(i + 2),
            b"*/" => open -= 1,
            _ => {
                i += 1;
                continue;
            }
        }
        i += 2;
    }
    Err(SyntaxError {
        code: "E0007",
        msg: "this comment is not closed; expected `*/`".to_string(),
        start: start as u32,
        end: start as u32 + 2,
    })
}

/// The lines of a `/* .. */` comment, without the `*` many people put before each.
fn block_comment_lines(inside: &str) -> Vec<String> {
    let line = |l: &str| {
        let l = l.trim();
        let l = l.strip_prefix('*').unwrap_or(l);
        l.strip_prefix(' ').unwrap_or(l).trim_end().to_string()
    };
    let mut lines: Vec<String> = inside.trim_matches('*').lines().map(line).collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    let first = lines.iter().take_while(|l| l.is_empty()).count();
    lines.split_off(first)
}

/// Whether `word` is one name of a variable, a field or a module.
pub(crate) fn is_name(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && T::keyword(word).is_none()
}

fn push(toks: &mut Vec<Token>, pending: &mut Vec<Comment>, t: T, s: usize, e: usize) {
    toks.push(Token {
        t,
        start: s as u32,
        end: e as u32,
        comments: mem::take(pending),
    });
}

pub fn lex(src: &str) -> Result<Vec<Token>, SyntaxError> {
    let mut errors = Vec::new();
    let toks = lex_all(src, &mut errors);
    match errors.into_iter().next() {
        Some(first) => Err(first),
        None => Ok(toks),
    }
}

/// Like `lex`, but goes on after an error, with what comes on the lines after it.
pub(crate) fn lex_all(src: &str, errors: &mut Vec<SyntaxError>) -> Vec<Token> {
    let mut toks = Vec::with_capacity(src.len() / 3 + 1);
    let mut at = 0;
    while let Err(e) = lex_from(src, at, &mut toks) {
        let end = e.end as usize;
        errors.push(e);
        at = src[end..].find('\n').map_or(src.len(), |i| end + i);
    }
    toks
}

/// Whether the last token can end a value that a `.` reads a part of.
fn ends_value(toks: &[Token]) -> bool {
    let last = toks.last().map(|t| &t.t);
    matches!(
        last,
        Some(T::RParen | T::RBracket | T::Question | T::Ident(_))
    )
}

/// Reads the tokens from the offset `at` on, and the end of the input.
fn lex_from(src: &str, at: usize, toks: &mut Vec<Token>) -> Result<(), SyntaxError> {
    let b = src.as_bytes();
    let mut i = at;
    let mut pending: Vec<Comment> = Vec::new();
    // Where the line starts that `i` is in.
    let mut line = at;

    while i < b.len() {
        let c = b[i];
        match c {
            b'\n' => {
                if let Some(c) = pending
                    .last_mut()
                    .filter(|_| src[line..i].trim().is_empty())
                {
                    c.spaced = true;
                }
                i += 1;
                line = i;
            }
            b' ' | b'\t' | b'\r' => i += 1,
            b'/' if b.get(i + 1) == Some(&b'/') => {
                let s = i + 2;
                let mut e = s;
                while e < b.len() && b[e] != b'\n' {
                    e += 1;
                }
                pending.push(Comment {
                    text: comment_text(&src[s..e]),
                    trails: !src[line..i].trim().is_empty(),
                    spaced: false,
                });
                i = e;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let end = block_comment_end(src, i)?;
                let trails = !src[line..i].trim().is_empty();
                for text in block_comment_lines(&src[i + 2..end - 2]) {
                    pending.push(Comment {
                        text,
                        trails,
                        spaced: false,
                    });
                }
                if let Some(last) = src[i..end].rfind('\n') {
                    line = i + last + 1;
                }
                i = end;
            }
            b'"' => {
                let (text, end) = lex_quoted(src, i)?;
                let t = match has_escaped_brace(&src[i..end]) {
                    true => T::Plain(text),
                    false => T::Str(text),
                };
                push(toks, &mut pending, t, i, end);
                i = end;
            }
            b'b' if b.get(i + 1) == Some(&b'"') && bytes_of(&src[i + 2..]).is_some() => {
                let (bytes, len) = bytes_of(&src[i + 2..]).unwrap_or_default();
                let end = i + 2 + len;
                push(toks, &mut pending, T::Raw(bytes), i, end);
                i = end;
            }
            b'b' if b.get(i + 1) == Some(&b'"') => {
                let (text, end) = lex_quoted(src, i + 1)?;
                push(toks, &mut pending, T::Bytes(text), i, end);
                i = end;
            }
            b'r' if raw_text(&src[i..]).is_some() => {
                let (text, len) = raw_text(&src[i..]).unwrap_or_default();
                push(toks, &mut pending, T::Plain(text), i, i + len);
                i += len;
            }
            // `b'a'` is the number of a byte: a `u8`, which is written out as a number.
            b'b' if b.get(i + 1) == Some(&b'\'') => {
                let (byte, end) = lex_byte(src, i + 1)?;
                let number = T::Typed(Box::new((byte.to_string(), "u8")));
                push(toks, &mut pending, number, i, end);
                i = end;
            }
            b'\'' if label_end(src, i, toks.last().map(|t| &t.t)).is_some() => {
                let end = label_end(src, i, toks.last().map(|t| &t.t)).unwrap_or(i + 1);
                let name = T::Label(src[i + 1..end].to_string());
                push(toks, &mut pending, name, i, end);
                i = end;
            }
            b'\'' => {
                let (text, end) = lex_char(src, i)?;
                push(toks, &mut pending, T::Char(text), i, end);
                i = end;
            }
            b'0'..=b'9' => {
                let (number, end) = lex_number(src, i)?;
                push(toks, &mut pending, number, i, end);
                i = end;
            }
            // `f(x).0` and `v[i].1.name`
            b'.' if b.get(i + 1).is_some_and(u8::is_ascii_digit) && ends_value(toks) => {
                push(toks, &mut pending, T::Dot, i, i + 1);
                let end = word_end(src, i + 1);
                let path = T::Ident(src[i + 1..end].to_string());
                push(toks, &mut pending, path, i + 1, end);
                i = end;
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let end = word_end(src, i);
                let word = &src[i..end];
                let t = T::keyword(word).unwrap_or_else(|| T::Ident(word.to_string()));
                push(toks, &mut pending, t, i, end);
                i = end;
            }
            _ => {
                let Some(t) = T::punctuation(&b[i..]) else {
                    let ch = src[i..].chars().next().unwrap_or('?');
                    return Err(SyntaxError {
                        code: "E0001",
                        msg: match ch {
                            '$' => "a program has no macros of its own; write a function, with `<T>` after its name if it takes several types, or write out what the macro stands for".to_string(),
                            _ => format!("unexpected character `{ch}`"),
                        },
                        start: i as u32,
                        end: (i + ch.len_utf8()) as u32,
                    });
                };
                let end = i + t.text().len();
                push(toks, &mut pending, t, i, end);
                i = end;
            }
        }
    }
    push(toks, &mut pending, T::Eof, b.len(), b.len());
    Ok(())
}
