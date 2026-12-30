//! Which variable a name means.
//!
//! What a reference is read as depends on the variable it is in, and one name can belong to
//! several of them: `let v = &mut t; *v += 1; let v = *v;`. While a function is read, `known`
//! says what its names stand for so far, `meant_later` finds what comes for a variable that was
//! just declared, and `told_apart` gives the variables of a whole body names of their own.

use std::ops::Range;

use crate::ast::{binding, patterns, Kind, Node};
use crate::lexer::{Token, T};
use crate::names;
use crate::types::Ty;

use super::Parser;

/// A variable of the current function that is a reference, or one that hides such a variable.
pub(super) struct Known {
    name: String,
    /// It is a `&mut`, with the type of what is there if a parameter says so.
    lent: Option<Option<Ty>>,
    /// It can come to stand for another place, and how: `&mut` or `&`.
    moves: Option<&'static str>,
}

impl Parser {
    /// How the variable stands for places, if it is one that can come to stand for another.
    pub(super) fn cursor(&self, name: &str) -> Option<&'static str> {
        self.known_as(name).and_then(|k| k.moves)
    }

    /// Whether the variable is a `&mut`, and the type of what is there if that is known.
    pub(super) fn lent_as(&self, name: &str) -> Option<Option<Ty>> {
        self.known_as(name).and_then(|k| k.lent)
    }

    fn known_as(&self, name: &str) -> Option<&Known> {
        self.known.iter().rev().find(|k| k.name == name)
    }

    /// Notes a variable that is declared here. One that is no reference matters only if it
    /// hides one that is.
    pub(super) fn declares_name(
        &mut self,
        name: &str,
        lent: Option<Option<Ty>>,
        moves: Option<&'static str>,
    ) {
        if lent.is_some() || moves.is_some() || self.known_as(name).is_some() {
            let name = name.to_string();
            self.known.push(Known { name, lent, moves });
        }
    }

    /// The same for all variables in `text` that are no references: `(a, mut b)`.
    pub(super) fn hides(&mut self, text: &str) {
        if !self.known.is_empty() {
            let all: Vec<&str> = names::all(text).collect();
            all.into_iter()
                .for_each(|name| self.declares_name(name, None, None));
        }
    }

    /// The same for what patterns give a name to.
    pub(super) fn hides_bound(&mut self, patterns: &[Node]) {
        if !self.known.is_empty() {
            let bound = patterns.iter().flat_map(binding);
            bound.for_each(|b| self.hides(&b.val));
        }
    }

    /// The tokens from here on in which `name` means the variable that is declared here or whose
    /// scope begins here.
    pub(super) fn meant_later(&self, name: &str) -> Vec<&[Token]> {
        meant(&self.toks[self.pos..], name)
    }
}

/// The pieces of `toks`, up to the end of the block they are in, in which `name` is not that of
/// another variable declared there, nor the name in such a declaration.
pub(super) fn meant<'t>(toks: &'t [Token], name: &str) -> Vec<&'t [Token]> {
    let (mut pieces, mut from, mut i, mut open) = (Vec::new(), 0, 0, 0);
    while i < toks.len() {
        match toks[i].t {
            T::LBrace | T::LParen | T::LBracket => open += 1,
            T::RBrace | T::RParen | T::RBracket => open -= 1,
            _ => {}
        }
        if open < 0 {
            break;
        }
        if let Some(other) = hidden(toks, i, name) {
            for stretch in other {
                pieces.push(&toks[from..stretch.start.max(from)]);
                // What lies between is whole, so nothing is open that was not before.
                (from, i) = (stretch.end, stretch.end);
            }
            // That a block ends says that a statement starts.
            from -= usize::from(from > 0 && toks[from - 1].t == T::RBrace);
            continue;
        }
        i += 1;
    }
    pieces.push(&toks[from..i]);
    pieces
}

/// Where the brackets close that are open at `from`, or one of `ends` stands outside of others.
pub(super) fn until(toks: &[Token], from: usize, ends: &[T]) -> usize {
    let mut open = 0;
    for (i, t) in toks.iter().enumerate().skip(from) {
        if open == 0 && ends.contains(&t.t) {
            return i;
        }
        match t.t {
            T::LBrace | T::LParen | T::LBracket => open += 1,
            T::RBrace | T::RParen | T::RBracket if open == 0 => return i,
            T::RBrace | T::RParen | T::RBracket => open -= 1,
            T::Eof => return i,
            _ => {}
        }
    }
    toks.len()
}

/// Where the function whose `fn` is at `from` has its body, or its `;` without one. A parameter can
/// have braces and a `;` of its own: `Point { x, .. }: Point, [a, b]: [u8; 2]`.
pub(super) fn end_of_header(toks: &[Token], from: usize) -> usize {
    until(toks, from, &[T::LBrace, T::Semi])
}

/// The end of the block that starts at `from`, or without one that of the expression there.
fn end_of_body(toks: &[Token], from: usize) -> usize {
    match toks.get(from).is_some_and(|t| t.t == T::LBrace) {
        true => (until(toks, from + 1, &[]) + 1).min(toks.len()),
        false => until(toks, from, &[T::Comma, T::Semi]),
    }
}

/// Whether the pattern gives its name to something. `name: ..` in braces is a field.
fn binds(pattern: &[Token], name: &str) -> bool {
    let mut in_braces = false;
    pattern.iter().enumerate().any(|(i, t)| {
        in_braces |= t.t == T::LBrace;
        let is_field = in_braces && pattern.get(i + 1).is_some_and(|t| t.t == T::Colon);
        matches!(&t.t, T::Ident(n) if n == name) && !is_field
    })
}

/// If a declaration of `name` starts at `at`, or the body of an arm that has one: the pattern
/// and the stretch in which the name means that one. What stands between them, as the value of
/// a `let` does, still means the one before.
fn hidden(toks: &[Token], at: usize, name: &str) -> Option<[Range<usize>; 2]> {
    let before = at.checked_sub(1).map(|i| &toks[i].t);
    match toks[at].t {
        T::Let => {
            let end = until(toks, at + 1, &[T::Assign, T::Semi]);
            if !binds(&toks[at + 1..end], name) {
                return None;
            }
            // `if let` and `while let` have a block, any other `let` the rest of the one around.
            if matches!(before, Some(T::If | T::While | T::AndAnd)) {
                let body = until(toks, end, &[T::LBrace]);
                return Some([at..end, body..end_of_body(toks, body)]);
            }
            let start = (until(toks, end, &[T::Semi]) + 1).min(toks.len());
            Some([at..end, start..until(toks, start, &[])])
        }
        T::For => {
            let end = until(toks, at + 1, &[T::In]);
            let body = until(toks, end, &[T::LBrace]);
            binds(&toks[at + 1..end], name).then(|| [at..end, body..end_of_body(toks, body)])
        }
        // A function inside of this one.
        T::Fn if matches!(toks.get(at + 1), Some(t) if matches!(t.t, T::Ident(_))) => {
            let body = until(toks, at + 1, &[T::LBrace, T::Semi]);
            Some([at..body, body..end_of_body(toks, body).max(at + 1)])
        }
        T::FatArrow => {
            let start = start_of_arm(toks, at);
            let guard = until(toks, start, &[T::If]).min(at);
            binds(&toks[start..guard], name).then(|| [start..at, at..end_of_body(toks, at + 1)])
        }
        T::Pipe if starts_lambda(before) => {
            let end = until(toks, at + 1, &[T::Pipe]);
            let mut body = end + 1;
            if toks.get(body).is_some_and(|t| t.t == T::Arrow) {
                body = until(toks, body, &[T::LBrace]);
            }
            binds(&toks[at + 1..end], name).then(|| [at..body, body..end_of_body(toks, body)])
        }
        _ => None,
    }
}

/// Whether a `|` after this token is the start of a lambda.
fn starts_lambda(before: Option<&T>) -> bool {
    match before {
        Some(T::Ident(word)) => word == "move",
        Some(t) => matches!(
            t,
            T::LParen | T::Comma | T::Assign | T::LBrace | T::Semi | T::Return
        ),
        None => true,
    }
}

/// Where the arm of a `match` starts whose `=>` is at `arrow`.
fn start_of_arm(toks: &[Token], arrow: usize) -> usize {
    let mut open = 0;
    for i in (0..arrow).rev() {
        match toks[i].t {
            // The block of the arm before needs no comma.
            T::RBrace
                if open == 0
                    && matches!(
                        toks[i + 1].t,
                        T::Ident(_)
                            | T::LParen
                            | T::LBracket
                            | T::Amp
                            | T::Minus
                            | T::True
                            | T::False
                            | T::Int(_)
                            | T::Str(_)
                            | T::Char(_)
                    ) =>
            {
                return i + 1
            }
            T::RBrace | T::RParen | T::RBracket => open += 1,
            T::LBrace | T::LParen | T::LBracket if open == 0 => return i + 1,
            T::LBrace | T::LParen | T::LBracket => open -= 1,
            T::Comma | T::Semi if open == 0 => return i + 1,
            _ => {}
        }
    }
    0
}

/// What stands between a name and its number while the names of a body are told apart. No name
/// in a program can have one.
pub(super) const APART: char = '\'';

/// The names in scope, each with what the variable is called for the time being.
type Scope = Vec<(String, String)>;

/// Gives each variable of a body that is declared with `let mut` a name that no other one has,
/// so that what is found for a name holds for one variable. `together` takes that back.
pub(super) fn told_apart(body: &mut Node) {
    let mut count = 0;
    apart(body, &mut Vec::new(), &mut count);
}

fn apart(n: &mut Node, scope: &mut Scope, count: &mut usize) {
    let outer = scope.len();
    match n.kind {
        Kind::Let | Kind::LetTuple | Kind::LetMut => {
            n.kids.iter_mut().for_each(|k| apart(k, scope, count));
            if n.kind == Kind::LetMut {
                *count += 1;
                let own = format!("{}{APART}{count}", n.val);
                scope.push((std::mem::replace(&mut n.val, own.clone()), own));
            } else {
                stay(&n.val, scope);
            }
            // It is there up to the end of the block.
            return;
        }
        Kind::Var | Kind::Assign => {
            let root = n.val.split('.').next().unwrap_or(&n.val);
            let known = scope.iter().rev().find(|(name, _)| name == root);
            if let Some((name, own)) = known {
                n.val = format!("{own}{}", &n.val[name.len()..]);
            }
        }
        Kind::ForEach | Kind::ForRange | Kind::ForThrough => {
            let body = n.kids.pop();
            n.kids.iter_mut().for_each(|k| apart(k, scope, count));
            stay(&n.val, scope);
            n.kids.extend(body.map(|mut body| {
                apart(&mut body, scope, count);
                body
            }));
            scope.truncate(outer);
            return;
        }
        Kind::Arm => {
            let bound = patterns(n).iter().flat_map(binding);
            let bound: Vec<String> = bound.map(|b| b.val.clone()).collect();
            bound.iter().for_each(|b| stay(b, scope));
        }
        Kind::Lambda => {
            let params = n.kids.iter().filter(|k| k.kind == Kind::Bind);
            params.for_each(|p| stay(&p.val, scope));
        }
        _ => {}
    }
    n.kids.iter_mut().for_each(|k| apart(k, scope, count));
    scope.truncate(outer);
}

/// Notes variables that keep their names.
fn stay(text: &str, scope: &mut Scope) {
    scope.extend(names::all(text).map(|name| (name.to_string(), name.to_string())));
}

/// The names as they were before `told_apart`.
pub(super) fn together(n: &mut Node) {
    if matches!(n.kind, Kind::LetMut | Kind::Var | Kind::Assign) {
        if let Some(at) = n.val.find(APART) {
            let after = n.val[at + 1..].find(|c: char| !c.is_ascii_digit());
            let end = after.map_or(n.val.len(), |i| at + 1 + i);
            n.val.replace_range(at..end, "");
        }
    }
    n.kids.iter_mut().for_each(together);
}
