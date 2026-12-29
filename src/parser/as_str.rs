//! What gives an `option` in Rust and not here, or only for some values.
//!
//! `max` and its like give the element, and stop the program when there is none. What a
//! program does with the result shows whether it takes it for an `option`.
//!
//! `as_str()` of a JSON value: A string of Rust has it too, and there it says nothing,
//! so it is left out when a file is read. It gives an `option` only for a JSON value,
//! and that shows in what is done with it, which in Rust a `str` does not allow. It is
//! read as `as_text` then.

use crate::ast::Node;
use crate::lexer::T;

use super::{habits, Parser};

/// What only an `Option` has.
const OF_OPTION: [&str; 11] = [
    "unwrap",
    "unwrap_or",
    "unwrap_or_default",
    "unwrap_or_else",
    "expect",
    "map",
    "map_or",
    "is_some",
    "is_none",
    "ok_or",
    "and_then",
];

/// What makes an iterator in Rust, where `max` is a function of iterators only.
const MAKES_ITERATOR: [&str; 14] = [
    "iter",
    "into_iter",
    "iter_mut",
    "copied",
    "cloned",
    "keys",
    "values",
    "chars",
    "bytes",
    "lines",
    "split",
    "split_whitespace",
    "windows",
    "chunks",
];

impl Parser {
    /// Whether there is an iterator of Rust in the statement that goes on here.
    pub(super) fn has_iterator(&self) -> bool {
        let rest = self.toks[self.pos..].iter().map(|t| &t.t);
        let mut rest = rest.take_while(|t| !matches!(t, T::Semi | T::Eof));
        rest.any(|t| match t {
            T::Ident(w) => w.split(['.', ':']).any(|w| MAKES_ITERATOR.contains(&w)),
            T::DotDot | T::DotDotEq => true,
            _ => false,
        })
    }

    /// Whether the value that comes next ends in a call of `max` or one of its like. What
    /// follows such a call, as `unwrap()`, says itself what it takes the result for.
    pub(super) fn ends_in_element(&self) -> bool {
        let mut open = 0;
        let mut last = "";
        for t in &self.toks[self.pos..] {
            match &t.t {
                T::LParen | T::LBracket | T::LBrace => open += 1,
                T::RParen | T::RBracket | T::RBrace if open == 0 => break,
                T::RParen | T::RBracket | T::RBrace => open -= 1,
                T::Comma | T::Semi | T::Eof if open == 0 => break,
                T::Eof => break,
                // It is an `Option` as before then.
                T::Ident(w) if open == 0 && (w == "copied" || w == "cloned") => {}
                T::Ident(w) if open == 0 => last = w.rsplit('.').next().unwrap_or(w),
                T::Dot => {}
                _ if open == 0 => last = "",
                _ => {}
            }
        }
        habits::gives_option_in_rust(last) && !self.beside.elements.iter().any(|e| e == last)
    }

    /// Whether something is done with the variable in the rest of its block that no `option`
    /// allows: arithmetic, or writing it with `{}`.
    pub(super) fn is_used_as_value(&self, name: &str) -> bool {
        let rest = &self.toks[self.pos..];
        let is_operator = |t: Option<&T>| {
            matches!(
                t,
                Some(
                    T::Plus
                        | T::Minus
                        | T::Star
                        | T::Slash
                        | T::Percent
                        | T::Lt
                        | T::Gt
                        | T::Le
                        | T::Ge
                )
            )
        };
        let at = |i: usize| rest.get(i).map(|t| &t.t);
        let mut open = 0;
        for (i, t) in rest.iter().enumerate() {
            match &t.t {
                T::LBrace => open += 1,
                T::RBrace if open == 0 => return false,
                T::RBrace => open -= 1,
                T::Ident(w) if w == name => {
                    let before = i.checked_sub(1).and_then(at);
                    if is_operator(before) || is_operator(at(i + 1)) {
                        return true;
                    }
                }
                T::Str(text) => {
                    let ways = [
                        format!("{{{name}}}"),
                        format!("{{{name}:"),
                        format!("{name}$"),
                    ];
                    let is_shown = ways.iter().any(|w| text.contains(w));
                    if is_shown && !text.contains(&format!("{{{name}:?}}")) {
                        return true;
                    }
                    let ends = |t: &T| matches!(t, T::Semi | T::Eof);
                    let args = rest[i..].iter().take_while(|t| !ends(&t.t));
                    let args: Vec<&T> = args.map(|t| &t.t).collect();
                    let is_alone = |w: &[&T]| {
                        w[0] == &T::Comma
                            && matches!(w[1], T::Ident(w) if w == name)
                            && matches!(w[2], T::Comma | T::RParen)
                    };
                    let has_holes = text.contains('{') && !text.contains(":?}");
                    if has_holes && args.windows(3).any(is_alone) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// Whether the variable, whose value was just read, is taken for an `option` in the rest
    /// of its block. `is_of_rust` says whether there was an iterator of Rust in that value:
    /// then `{:?}` writes it as one.
    pub(super) fn is_used_as_option(&self, name: &str, is_of_rust: bool) -> bool {
        let is_name = |t: Option<&T>| matches!(t, Some(T::Ident(w)) if w == name);
        let rest = &self.toks[self.pos..];
        let at = |i: usize| rest.get(i).map(|t| &t.t);
        let (mut open, mut in_pattern, mut quotes) = (0, false, None);
        for i in 0..rest.len() {
            match &rest[i].t {
                T::LBrace => open += 1,
                T::RBrace if open == 0 => return false,
                T::RBrace => open -= 1,
                T::LParen if i > 1 && at(i - 1) == Some(&T::Bang) => quotes = Some(open),
                T::Semi => (quotes, in_pattern) = (None, false),
                T::Ident(w) if w == "Some" || w == "None" => in_pattern = true,
                T::Assign if in_pattern && is_name(at(i + 1)) => return true,
                T::Match if is_name(at(i + 1)) => return true,
                T::EqEq | T::NotEq | T::Lt | T::Gt | T::Le | T::Ge
                    if i > 0 && is_name(at(i - 1)) =>
                {
                    if matches!(at(i + 1), Some(T::Ident(w)) if w == "Some" || w == "None") {
                        return true;
                    }
                }
                // `println!("{m:?}")` and `println!("{:?}", m)`
                T::Str(text) if quotes.is_some() && is_of_rust => {
                    if text.contains(&format!("{{{name}:?}}")) {
                        return true;
                    }
                    let ends = |t: &T| matches!(t, T::Semi | T::Eof);
                    let args = rest[i..].iter().take_while(|t| !ends(&t.t));
                    let args: Vec<&T> = args.map(|t| &t.t).collect();
                    let is_alone = |w: &[&T]| {
                        w[0] == &T::Comma
                            && is_name(Some(w[1]))
                            && matches!(w[2], T::Comma | T::RParen)
                    };
                    if text.contains(":?}") && args.windows(3).any(is_alone) {
                        return true;
                    }
                }
                T::Ident(w) => {
                    let of_it = w.strip_prefix(name).and_then(|r| r.strip_prefix('.'));
                    let function = of_it.map(|r| r.split('.').next().unwrap_or(r));
                    if function.is_some_and(|f| OF_OPTION.contains(&f)) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// Whether what comes next can only be done with an `option`.
    pub(super) fn gives_option(&self) -> bool {
        let token = |ahead: usize| self.toks.get(self.pos + ahead).map(|t| &t.t);
        let word = |ahead: usize| match token(ahead) {
            Some(T::Ident(w)) => Some(w.as_str()),
            _ => None,
        };
        let is_of_option = |w: &str| OF_OPTION.contains(&w.split('.').next().unwrap_or(w));
        match token(0) {
            Some(T::Dot) => word(1).is_some_and(is_of_option),
            Some(T::Question) => true,
            // `x.as_str() == Some(..)`
            Some(T::EqEq | T::NotEq) => matches!(word(1), Some("Some" | "None")),
            _ => word(0)
                .and_then(|w| w.strip_prefix('.'))
                .is_some_and(is_of_option),
        }
    }

    /// The value that stands before this point, which a pattern takes for an `option`:
    /// an `as_str()` that was just left out is put back.
    pub(super) fn as_option(&self, value: Node) -> Node {
        if self.said_str == Some(self.pos) {
            return habits::call(".as_text", vec![value]);
        }
        habits::as_option(value)
    }
}
