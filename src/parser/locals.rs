//! Which names in a file are variables. `use shapes::area;` and `let area = area(2.0);` can stand
//! beside each other: before the end of that statement `area` is the function and behind it the
//! variable, until the block ends.

use std::collections::{HashMap, HashSet};

use crate::lexer::{Token, T};

/// Where the names of functions are those of variables, as ranges of tokens.
pub(super) struct Locals {
    known: HashMap<String, Vec<(usize, usize)>>,
}

/// The first token from `from` on for which `is_end` holds and that is in no brackets opened
/// since. The bracket that closes what is around it ends the search as well.
fn at_level(toks: &[Token], from: usize, is_end: impl Fn(&T) -> bool) -> usize {
    let mut open = 0usize;
    for (i, t) in toks.iter().enumerate().skip(from) {
        if open == 0 && is_end(&t.t) {
            return i;
        }
        match t.t {
            T::LParen | T::LBracket | T::LBrace => open += 1,
            T::RParen | T::RBracket | T::RBrace if open == 0 => return i,
            T::RParen | T::RBracket | T::RBrace => open -= 1,
            _ => {}
        }
    }
    toks.len()
}

/// Just behind the bracket that closes the one at `from`.
fn behind(toks: &[Token], from: usize) -> usize {
    (at_level(toks, from + 1, |_| false) + 1).min(toks.len())
}

/// Where a value ends that starts at `from` and stands among others.
fn end_of_value(toks: &[Token], from: usize) -> usize {
    match toks.get(from).map(|t| &t.t) {
        Some(T::LBrace) => behind(toks, from),
        _ => at_level(toks, from, |t| matches!(t, T::Comma | T::Semi)),
    }
}

/// Whether a `|` at `at` starts the parameters of a lambda.
fn starts_lambda(toks: &[Token], at: usize) -> bool {
    at.checked_sub(1).is_none_or(|i| match &toks[i].t {
        T::Ident(w) => w == "move",
        t => matches!(
            t,
            T::LParen
                | T::LBracket
                | T::LBrace
                | T::RBrace
                | T::Comma
                | T::Semi
                | T::Colon
                | T::Assign
                | T::FatArrow
                | T::Return
                | T::AndAnd
                | T::OrOr
        ),
    })
}

/// Where the pattern starts that ends before the `=>` at `end`.
fn start_of_pattern(toks: &[Token], end: usize) -> usize {
    let mut open = 0usize;
    for i in (0..end).rev() {
        match toks[i].t {
            // The block of the arm before, and not the fields of a struct.
            T::RBrace if open == 0 && i + 1 < end => {
                if !matches!(toks[i + 1].t, T::If | T::Pipe | T::Comma) {
                    return i + 1;
                }
                open += 1;
            }
            T::RParen | T::RBracket | T::RBrace => open += 1,
            T::LParen | T::LBracket | T::LBrace | T::Comma if open == 0 => return i + 1,
            T::LParen | T::LBracket | T::LBrace => open -= 1,
            _ => {}
        }
    }
    0
}

/// Where the parameters of the function at `at` open.
fn parameters(toks: &[Token], at: usize) -> Option<usize> {
    let mut angles = 0i32;
    for (i, t) in toks.iter().enumerate().skip(at + 1) {
        match t.t {
            T::Lt => angles += 1,
            T::Gt => angles -= 1,
            T::Shr => angles -= 2,
            T::LParen if angles <= 0 => return Some(i),
            T::LBrace | T::Semi | T::Eof => return None,
            _ => {}
        }
    }
    None
}

impl Locals {
    /// Looks for variables that are called like one of `functions`.
    pub(super) fn find(toks: &[Token], functions: &HashSet<&str>) -> Locals {
        let mut found = Locals {
            known: HashMap::new(),
        };
        if functions.is_empty() {
            return found;
        }
        for (i, t) in toks.iter().enumerate() {
            match t.t {
                T::Let => {
                    let ends = |t: &T| matches!(t, T::Assign | T::Semi);
                    let sign = at_level(toks, i + 1, ends);
                    let is_question =
                        i > 0 && matches!(toks[i - 1].t, T::If | T::While | T::AndAnd);
                    let from = match is_question {
                        true => at_level(toks, sign, |t| *t == T::LBrace),
                        false => at_level(toks, sign, |t| *t == T::Semi),
                    };
                    let to = match is_question {
                        true => behind(toks, from),
                        false => at_level(toks, from + 1, |_| false),
                    };
                    found.binds(toks, functions, (i + 1, sign), (from, to));
                }
                T::For => {
                    let within = at_level(toks, i + 1, |t| matches!(t, T::In | T::LBrace));
                    if toks.get(within).is_some_and(|t| t.t == T::In) {
                        let from = at_level(toks, within, |t| *t == T::LBrace);
                        found.binds(toks, functions, (i + 1, within), (from, behind(toks, from)));
                    }
                }
                T::Fn => {
                    let Some(open) = parameters(toks, i) else {
                        continue;
                    };
                    let close = behind(toks, open);
                    let body = at_level(toks, close, |t| matches!(t, T::LBrace | T::Semi));
                    if toks.get(body).is_some_and(|t| t.t == T::LBrace) {
                        found.binds(
                            toks,
                            functions,
                            (open + 1, close),
                            (body, behind(toks, body)),
                        );
                    }
                }
                T::Pipe if starts_lambda(toks, i) => {
                    let close = at_level(toks, i + 1, |t| *t == T::Pipe);
                    let end = end_of_value(toks, close + 1);
                    found.binds(toks, functions, (i + 1, close), (close, end));
                }
                T::FatArrow => {
                    let start = start_of_pattern(toks, i);
                    let end = at_level(toks, start, |t| matches!(t, T::If | T::FatArrow));
                    found.binds(
                        toks,
                        functions,
                        (start, end),
                        (end, end_of_value(toks, i + 1)),
                    );
                }
                _ => {}
            }
        }
        found
    }

    /// Notes the names in `pattern` that are new variables, which are there in `scope`.
    fn binds(
        &mut self,
        toks: &[Token],
        functions: &HashSet<&str>,
        pattern: (usize, usize),
        scope: (usize, usize),
    ) {
        for i in pattern.0..pattern.1.min(toks.len()) {
            let T::Ident(name) = &toks[i].t else {
                continue;
            };
            let next = |n: usize| toks.get(i + n).map(|t| &t.t);
            let is_other = matches!(next(1), Some(T::LParen | T::LBrace))
                || next(1) == Some(&T::Colon) && next(2) == Some(&T::Colon);
            if functions.contains(name.as_str()) && !is_other {
                let known = self.known.entry(name.clone()).or_default();
                known.push((i, i + 1));
                known.push(scope);
            }
        }
    }

    /// Whether `name` is a variable at the token `at`.
    pub(super) fn has(&self, name: &str, at: usize) -> bool {
        let known = self.known.get(name);
        known.is_some_and(|all| all.iter().any(|(from, to)| (*from..*to).contains(&at)))
    }
}

/// Whether the text at `at` is followed by a value of this name: `format!("{n}", n = 3)`.
pub(super) fn is_named_after(toks: &[Token], at: usize, name: &str) -> bool {
    let end = at_level(toks, at + 1, |_| false);
    let mut names = toks[at + 1..end.max(at + 1)].windows(3);
    names.any(|w| {
        w[0].t == T::Comma && w[2].t == T::Assign && matches!(&w[1].t, T::Ident(n) if n == name)
    })
}
