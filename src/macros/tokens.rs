//! The tokens of Rust as a macro sees them. `a.b::c` is five of them here and one name for the
//! parser, and a number stays as it is written.

use std::borrow::Cow;

use crate::lexer::{block_comment_end, lex_quoted, raw_text};

/// What `$x:expr` and the like stand for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Frag {
    Ident,
    Lifetime,
    Tt,
    Expr,
    Ty,
    Literal,
    Pat,
    PatParam,
    Stmt,
    Block,
    Path,
    Vis,
    Item,
    Meta,
}

impl Frag {
    pub(super) fn named(name: &str) -> Option<Frag> {
        Some(match name {
            "ident" => Frag::Ident,
            "lifetime" => Frag::Lifetime,
            "tt" => Frag::Tt,
            "expr" | "expr_2021" => Frag::Expr,
            "ty" => Frag::Ty,
            "literal" => Frag::Literal,
            "pat" => Frag::Pat,
            "pat_param" => Frag::PatParam,
            "stmt" => Frag::Stmt,
            "block" => Frag::Block,
            "path" => Frag::Path,
            "vis" => Frag::Vis,
            "item" => Frag::Item,
            "meta" => Frag::Meta,
            _ => return None,
        })
    }

    /// Whether what it stands for is handed on token by token. All others stay one thing, which
    /// another macro takes as a whole.
    pub(super) fn is_loose(self) -> bool {
        matches!(self, Frag::Ident | Frag::Lifetime | Frag::Tt)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum K {
    Word,
    /// `'a`, with its `'`.
    Life,
    Lit,
    Punct,
    Open,
    Close,
    /// What a fragment stands for is between these two, of which nobody sees a sign.
    In(Frag),
    Out,
}

#[derive(Clone, Debug)]
pub(super) struct Tok<'s> {
    pub(super) k: K,
    pub(super) s: Cow<'s, str>,
    /// Where it stands in the file, for one that is written there and not in a macro.
    pub(super) at: Option<u32>,
    /// The next one follows without a space.
    pub(super) glued: bool,
    /// It is the last one of its line.
    pub(super) ends_line: bool,
    /// Which writing out of a macro it is from, 0 for the file.
    pub(super) mark: u32,
}

impl<'s> Tok<'s> {
    pub(super) fn made(k: K, s: impl Into<Cow<'s, str>>) -> Tok<'s> {
        Tok {
            k,
            s: s.into(),
            at: None,
            glued: false,
            ends_line: false,
            mark: 0,
        }
    }

    pub(super) fn is(&self, text: &str) -> bool {
        matches!(self.k, K::Punct | K::Open | K::Close | K::Word) && self.s == text
    }

    pub(super) fn is_word(&self) -> bool {
        self.k == K::Word
    }

    pub(super) fn is_hidden(&self) -> bool {
        matches!(self.k, K::In(_) | K::Out)
    }

    /// Whether it says the same in a pattern.
    pub(super) fn same(&self, other: &Tok) -> bool {
        self.k == other.k && self.s == other.s && !self.is_hidden()
    }

    pub(super) fn is_text(&self) -> bool {
        self.k == K::Lit && self.s.ends_with(['"', '#'])
    }
}

/// Punctuation of more than one character, the longest first.
const LONG: [&str; 25] = [
    "..=", "...", "<<=", ">>=", "::", "->", "=>", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=",
    "*=", "/=", "%=", "^=", "&=", "|=", "<<", ">>", "..", "",
];

fn is_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The length of the number at the start of `rest`. After a `.` it is the place of a value in a
/// tuple, in which no other `.` can be.
fn number_length(rest: &str, is_place: bool) -> usize {
    let run = |from: usize| {
        rest[from..]
            .find(|c| !is_part(c))
            .unwrap_or(rest[from..].len())
    };
    let mut len = run(0);
    if is_place {
        return len;
    }
    let is_decimal = !rest.starts_with("0x") && !rest.starts_with("0b") && !rest.starts_with("0o");
    if is_decimal && rest[len..].starts_with('.') {
        let after = rest[len + 1..].chars().next();
        match after {
            Some(c) if c.is_ascii_digit() => len += 1 + run(len + 1),
            Some(c) if is_part(c) || c == '.' => return len,
            _ => return len + 1,
        }
    }
    let signed = rest[len..].starts_with(['+', '-'])
        && rest[len + 1..].starts_with(|c: char| c.is_ascii_digit());
    if is_decimal && rest[..len].ends_with(['e', 'E']) && signed {
        len += 1 + run(len + 1);
    }
    len
}

/// The end of the literal or the lifetime at `at`, which starts with one of `"'br`.
fn quoted(src: &str, at: usize) -> Option<(K, usize)> {
    let rest = &src[at..];
    let text = |from: usize| lex_quoted(src, from).ok().map(|(_, end)| (K::Lit, end));
    if rest.starts_with('"') {
        return text(at);
    }
    if rest.starts_with("b\"") || rest.starts_with("c\"") {
        // `b"\xFF"` is no text, so what is escaped is only gone over.
        let mut bytes = rest.bytes().enumerate().skip(2);
        while let Some((i, b)) = bytes.next() {
            match b {
                b'\\' => {
                    bytes.next();
                }
                b'"' => return Some((K::Lit, at + i + 1)),
                _ => {}
            }
        }
        return None;
    }
    let raw = rest.strip_prefix('b').unwrap_or(rest);
    if let Some((_, len)) = raw_text(raw) {
        return Some((K::Lit, at + rest.len() - raw.len() + len));
    }
    if rest.starts_with("b'") {
        let end = rest[2..]
            .find('\'')
            .filter(|_| !rest[2..].starts_with('\\'));
        let end = end.or_else(|| rest[4..].find('\'').map(|i| i + 2));
        return end.map(|i| (K::Lit, at + 2 + i + 1));
    }
    let inside = rest.strip_prefix('\'')?;
    let first = inside.chars().next()?;
    if first == '\\' || inside[first.len_utf8()..].starts_with('\'') {
        return text(at);
    }
    let len = inside.find(|c| !is_part(c)).unwrap_or(inside.len());
    (len > 0).then_some((K::Life, at + 1 + len))
}

/// `/// text` is `#[doc = "text"]` for a macro.
fn documentation<'s>(line: &str, out: &mut Vec<Tok<'s>>) {
    let text = format!("\"{}\"", escaped(line));
    let parts = [
        (K::Punct, "#"),
        (K::Open, "["),
        (K::Word, "doc"),
        (K::Punct, "="),
    ];
    out.extend(parts.map(|(k, s)| Tok::made(k, s)));
    out.push(Tok::made(K::Lit, text));
    out.push(Tok {
        ends_line: true,
        ..Tok::made(K::Close, "]")
    });
}

/// A text as it stands between quotes.
pub(super) fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// The tokens of a file. None if it has something that is no token, or a bracket without the
/// other one: that is for the lexer and the parser to say.
pub(super) fn read(src: &str) -> Option<Vec<Tok<'_>>> {
    let mut out: Vec<Tok> = Vec::with_capacity(src.len() / 3);
    let mut open: Vec<u8> = Vec::new();
    let mut at = 0;
    while at < src.len() {
        let rest = &src[at..];
        let first = rest.chars().next()?;
        if first.is_whitespace() {
            if let Some(last) = out.last_mut() {
                last.glued = false;
                last.ends_line |= first == '\n';
            }
            at += first.len_utf8();
            continue;
        }
        if rest.starts_with("//") {
            let line = rest.lines().next().unwrap_or(rest);
            let is_doc = line.starts_with("///") && !line.starts_with("////");
            if let Some(last) = out.last_mut() {
                last.glued = false;
                last.ends_line = true;
            }
            if is_doc {
                let from = out.len();
                documentation(&line[3..], &mut out);
                // All of it stands at the comment, so that nothing is lost of a file in which
                // no macro takes it.
                out[from..].iter_mut().for_each(|t| t.at = Some(at as u32));
            }
            at += line.len();
            continue;
        }
        if rest.starts_with("/*") {
            if let Some(last) = out.last_mut() {
                last.glued = false;
            }
            let end = block_comment_end(src, at).ok()?;
            let text = &src[at..end];
            let is_doc = text.starts_with("/**") && !text.starts_with("/***") && text.len() > 4;
            if is_doc {
                let from = out.len();
                documentation(&text[3..text.len() - 2], &mut out);
                out[from..].iter_mut().for_each(|t| t.at = Some(at as u32));
            }
            at = end;
            continue;
        }
        let is_place = out.last().is_some_and(|t| t.is("."));
        let (k, end) = match first {
            '"' | '\'' => quoted(src, at)?,
            'b' | 'r' | 'c' if quoted(src, at).is_some() => quoted(src, at)?,
            c if c.is_ascii_digit() => (K::Lit, at + number_length(rest, is_place)),
            c if is_part(c) => {
                let mark = if rest.starts_with("r#") { 2 } else { 0 };
                let len = mark
                    + rest[mark..]
                        .find(|c| !is_part(c))
                        .unwrap_or(rest.len() - mark);
                (K::Word, at + len)
            }
            '(' | '[' | '{' => {
                open.push(match first {
                    '(' => b')',
                    '[' => b']',
                    _ => b'}',
                });
                (K::Open, at + 1)
            }
            ')' | ']' | '}' => {
                if open.pop() != Some(first as u8) {
                    return None;
                }
                (K::Close, at + 1)
            }
            c if c.is_ascii_punctuation() => {
                let long = LONG.iter().find(|p| rest.starts_with(**p));
                (K::Punct, at + long.map_or(1, |p| p.len().max(1)))
            }
            _ => return None,
        };
        out.push(Tok {
            k,
            s: Cow::Borrowed(&src[at..end]),
            at: Some(at as u32),
            glued: true,
            ends_line: false,
            mark: 0,
        });
        at = end;
    }
    open.is_empty().then_some(out)
}

/// Where the bracket at `at` closes, or a fragment ends.
pub(super) fn close_of(t: &[Tok], at: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, tok) in t.iter().enumerate().skip(at) {
        match tok.k {
            K::Open | K::In(_) => depth += 1,
            K::Close | K::Out => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Where the bracket opens that closes at `at`.
pub(super) fn open_of(t: &[Tok], at: usize) -> Option<usize> {
    let mut depth = 0usize;
    for i in (0..=at).rev() {
        match t[i].k {
            K::Close | K::Out => depth += 1,
            K::Open | K::In(_) => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether `stringify!` writes a space between two tokens that have one in the text.
fn may_part(a: &Tok, b: &Tok) -> bool {
    let is_point = |t: &Tok| t.k == K::Punct;
    if a.is(".") && !is_point(b) || matches!(&*b.s, "," | ";" | ".") && !is_point(a) {
        return false;
    }
    if b.is("(") && a.is_word() {
        return is_reserved(&a.s) && !matches!(&*a.s, "fn" | "Self" | "pub");
    }
    let is_inside = matches!(&*a.s, "(" | "[") && a.k == K::Open
        || matches!(&*b.s, ")" | "]") && b.k == K::Close;
    !is_inside && !(a.is("#") && b.is("["))
}

pub(super) fn is_reserved(word: &str) -> bool {
    matches!(
        word,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
    )
}

/// What `stringify!` makes of some tokens.
pub(super) fn stringified(t: &[Tok]) -> String {
    let mut out = String::new();
    let mut last: Option<&Tok> = None;
    for tok in t.iter().filter(|t| !t.is_hidden()) {
        if last.is_some_and(|a| !a.glued && may_part(a, tok)) {
            out.push(' ');
        }
        out.push_str(&tok.s);
        last = Some(tok);
    }
    out
}

/// Whether two tokens would be read as one, or as others, without a space between them.
pub(super) fn needs_space(last: Option<char>, next: Option<char>) -> bool {
    let (Some(a), Some(b)) = (last, next) else {
        return false;
    };
    let is_word = |c: char| is_part(c) || matches!(c, '"' | '\'');
    let joins = |c: char| "&|<>=!+-*/%^.:#".contains(c);
    is_word(a) && is_word(b) || joins(a) && joins(b)
}

/// Whether a space goes between two tokens in the text that the parser reads. A path has none,
/// so that it is one name there.
pub(super) fn is_apart(a: &Tok, b: &Tok) -> bool {
    let is_joint = |t: &Tok| matches!(&*t.s, "." | "::") && t.k == K::Punct;
    if is_joint(a) || is_joint(b) {
        return false;
    }
    !a.glued && may_part(a, b) || needs_space(a.s.chars().last(), b.s.chars().next())
}
