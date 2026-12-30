//! The text that the parser reads: the file as it is, with the tokens a macro stands for where
//! it is called.

use super::extent::{shape, ty, Shape};
use super::tokens::{close_of, is_apart, needs_space, Frag, Tok, K};
use super::{Call, Origin, Piece, Written};
use crate::lexer::lex_quoted;

pub(super) struct Text<'s> {
    src: &'s str,
    out: String,
    pieces: Vec<Piece>,
    calls: Vec<Call>,
}

/// Whether something ends an expression that has nothing around it.
fn is_edge_after(t: Option<&Tok>) -> bool {
    t.is_none_or(|t| matches!(&*t.s, ")" | "]" | "}" | "," | ";" | "=>") && t.k != K::Lit)
}

/// Whether an expression can start behind this as if nothing stood before it.
fn is_edge_before(t: Option<&Tok>) -> bool {
    const EDGES: [&str; 25] = [
        "(", "[", "{", "}", ",", ";", "=", "=>", ":", "->", "return", "let", "+=", "-=", "*=",
        "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", "as", "else", "move",
    ];
    t.is_none_or(|t| t.k != K::Lit && EDGES.contains(&&*t.s))
}

/// Whether an expression needs `( )` where it goes, so that nothing around it takes a part.
fn needs_brackets(before: Option<&Tok>, all: &[Tok], after: Option<&Tok>) -> bool {
    let is = |t: Option<&Tok>, any_of: &[&str]| t.is_some_and(|t| any_of.contains(&&*t.s));
    let Some(shape) = shape(all) else {
        return false;
    };
    // `Vec<$t>`: what looks like an expression is a type.
    if is(before, &["<"]) && is(after, &[">", ","]) && shape != Shape::Loose {
        return false;
    }
    match shape {
        Shape::Whole => false,
        Shape::Prefixed => is(after, &[".", "?", "(", "["]) || is(before, &["-", "&", "*", "!"]),
        Shape::Literal | Shape::Loose => {
            let is_header = shape == Shape::Loose
                && is(before, &["if", "while", "match", "in"])
                && is(after, &["{"])
                && !all.iter().any(|t| t.is("{"));
            let is_edge = is_edge_after(after) || is(after, &["="]) && is(before, &["let", ":"]);
            !is_header && !(is_edge && is_edge_before(before))
        }
    }
}

impl<'s> Text<'s> {
    pub(super) fn new(src: &'s str) -> Text<'s> {
        Text {
            src,
            out: String::with_capacity(src.len() * 2),
            pieces: Vec::new(),
            calls: Vec::new(),
        }
    }

    /// The file as it is, from one offset to another.
    pub(super) fn keep(&mut self, from: usize, to: usize) {
        let Some(part) = self.src.get(from..to).filter(|part| !part.is_empty()) else {
            return;
        };
        if needs_space(self.out.chars().last(), part.chars().next()) {
            self.out.push(' ');
        }
        self.pieces.push(Piece {
            out: self.out.len() as u32,
            from: Origin::There(from as u32),
        });
        self.out.push_str(part);
    }

    /// Takes the comments away that stand right above what comes next, which is no part of the
    /// new text.
    pub(super) fn without_comments_above(&mut self) {
        loop {
            let above = self.out.trim_end_matches([' ', '\t']);
            let Some(line) = above.strip_suffix('\n') else {
                return;
            };
            let start = line.rfind('\n').map_or(0, |i| i + 1);
            let is_kept = self.pieces.last().is_some_and(|p| p.out as usize <= start);
            if !line[start..].trim_start().starts_with("//") || !is_kept {
                return;
            }
            self.out.truncate(start);
        }
    }

    /// Starts what the call of `name` from one offset to another stands for.
    pub(super) fn call(&mut self, name: &str, start: usize, end: usize) {
        self.calls.push(Call {
            start: start as u32,
            end: end as u32,
            name: name.to_string(),
        });
    }

    /// What the last call stands for, between two tokens of the file.
    pub(super) fn made(&mut self, t: &[Tok], before: Option<&Tok>, after: Option<&Tok>) {
        let mut last = Last {
            tok: before.cloned(),
            is_fresh: true,
        };
        self.write(t, &mut last, after);
    }

    fn write<'t>(&mut self, t: &[Tok<'t>], last: &mut Last<'t>, after: Option<&Tok<'t>>) {
        let mut i = 0;
        while i < t.len() {
            if let Some(end) = self.documentation(&t[i..]) {
                i += end;
                last.is_fresh = true;
                last.tok = None;
                continue;
            }
            let tok = &t[i];
            // `<$t>::MAX`
            let in_angles = tok.is("<")
                && matches!(t.get(i + 1).map(|t| t.k), Some(K::In(_)))
                && close_of(t, i + 1).is_some_and(|end| {
                    t.get(end + 1).is_some_and(|t| t.is(">"))
                        && t.get(end + 2).is_some_and(|t| t.is("::"))
                        && ty(&t[i + 2..end], 0) == Some(end - i - 2)
                        && is_path(&t[i + 2..end])
                });
            let at = i + usize::from(in_angles);
            let K::In(frag) = t[at].k else {
                if !tok.is_hidden() {
                    self.token(tok, last);
                }
                i += 1;
                continue;
            };
            let Some(end) = close_of(t, at) else { return };
            let inner = &t[at + 1..end];
            i = end + 1 + usize::from(in_angles);
            let next = t[i..].iter().find(|t| !t.is_hidden()).or(after);
            if next.is_some_and(|t| t.is("::")) && is_path(inner) {
                let inner = turbofished(inner);
                self.write(&inner, last, next);
            } else if matches!(frag, Frag::Expr | Frag::Literal)
                && needs_brackets(last.tok.as_ref(), inner, next)
            {
                let glued = |k: K, s: &'static str| Tok {
                    glued: true,
                    ..Tok::made(k, s)
                };
                self.token(&glued(K::Open, "("), last);
                let close = Tok::made(K::Close, ")");
                self.write(inner, last, Some(&close));
                self.token(&close, last);
            } else {
                self.write(inner, last, next);
            }
        }
    }

    fn token<'t>(&mut self, tok: &Tok<'t>, last: &mut Last<'t>) {
        if last.is_fresh {
            if needs_space(self.out.chars().last(), tok.s.chars().next()) {
                self.out.push(' ');
            }
        } else if let Some(before) = &last.tok {
            if before.ends_line {
                self.out.push('\n');
            } else if is_apart(before, tok) {
                self.out.push(' ');
            }
        }
        let call = self.calls.len().saturating_sub(1) as u32;
        let is_same = matches!(self.pieces.last(), Some(Piece { from: Origin::Call(k), .. }) if *k == call)
            && tok.at.is_none();
        if !is_same {
            self.pieces.push(Piece {
                out: self.out.len() as u32,
                from: tok.at.map_or(Origin::Call(call), Origin::There),
            });
        }
        self.out.push_str(&tok.s);
        last.tok = Some(tok.clone());
        last.is_fresh = false;
    }

    /// `#[doc = "text"]` at the start, as the comment it was. The number of its tokens.
    fn documentation(&mut self, t: &[Tok]) -> Option<usize> {
        if t.first()?.is_hidden() {
            return None;
        }
        let mut seen = t.iter().enumerate().filter(|(_, t)| !t.is_hidden());
        let mut next = || seen.next();
        let ((_, mark), (_, open)) = (next()?, next()?);
        if !mark.is("#") || !open.is("[") {
            return None;
        }
        let ((_, doc), (_, equals)) = (next()?, next()?);
        let ((_, text), (end, close)) = (next()?, next()?);
        let is_doc = doc.is("doc") && equals.is("=") && close.is("]");
        if !is_doc || !text.s.starts_with('"') {
            return None;
        }
        let (lines, _) = lex_quoted(&text.s, 0).ok()?;
        self.pieces.push(Piece {
            out: self.out.len() as u32,
            from: Origin::Call(self.calls.len().saturating_sub(1) as u32),
        });
        self.out.push('\n');
        for line in lines.lines() {
            self.out.push_str("///");
            self.out.push_str(line);
            self.out.push('\n');
        }
        Some(end + 1)
    }

    pub(super) fn end(self, names: Vec<String>) -> (String, Written) {
        let map = Written {
            source: self.src.to_string(),
            pieces: self.pieces,
            calls: self.calls,
            names,
        };
        (self.out, map)
    }
}

/// The token that was written last.
struct Last<'t> {
    tok: Option<Tok<'t>>,
    /// It is one of the file, whose spaces stand there already.
    is_fresh: bool,
}

/// Whether a type is a name, with its types.
fn is_path(t: &[Tok]) -> bool {
    let first = t.iter().find(|t| !t.is_hidden());
    first.is_some_and(|t| t.is_word() && !matches!(&*t.s, "dyn" | "impl" | "fn"))
        && ty(t, 0) == Some(t.len())
}

/// `Vec<i64>` as it stands before a `::` in a value: `Vec::<i64>`.
fn turbofished<'t>(t: &[Tok<'t>]) -> Vec<Tok<'t>> {
    let mut out = Vec::with_capacity(t.len() + 1);
    let mut depth = 0i32;
    for tok in t {
        let opens = tok.is("<");
        let is_said = out.iter().rev().find(|t: &&Tok| !t.is_hidden());
        if opens && depth == 0 && !is_said.is_some_and(|t| t.is("::")) {
            out.push(Tok {
                glued: true,
                ..Tok::made(K::Punct, "::")
            });
        }
        depth += match &*tok.s {
            _ if tok.k != K::Punct => 0,
            "<" => 1,
            ">" => -1,
            ">>" => -2,
            _ => 0,
        };
        out.push(tok.clone());
    }
    out
}
