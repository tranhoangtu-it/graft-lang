//! References that get another target: `s = &s[1..];` for a `mut s: &str`.
//!
//! A parameter of reference type stands for the value of the caller, and an assignment to it
//! goes there. With `mut` before its name, as only Rust has it, `x = ..` gives the variable
//! itself another target and leaves the caller alone. A function with such a parameter
//! begins with a variable of its own under that name: one that stands for one place after the
//! other, or for a text or a list one that has a copy.

use crate::ast::{Kind, Node, Span};
use crate::lexer::T;
use crate::types::Ty;

use super::{habits, Parser};

/// A parameter `mut x: &T`.
pub(super) struct Own {
    pub(super) name: String,
    pub(super) ty: Ty,
    pub(super) span: Span,
}

/// Whether what a reference leads to is a number or the like, which is a value of its own as
/// soon as it has another name.
fn is_plain(ty: Ty) -> bool {
    ty.is_whole() || ty.has_point() || ty.is_wide() || matches!(ty, Ty::Bool | Ty::Char)
}

/// The value with the places it is, or that the ways through it end in, lent by `how`.
pub(super) fn as_places(mut value: Node, how: &str) -> Node {
    match value.kind {
        _ if habits::is_place(&value) => {
            let span = value.span;
            return Node::new(Kind::Ref, how, vec![value]).at(span);
        }
        Kind::If | Kind::Match => {
            let ways = value.kids.split_off(1);
            let ways = ways.into_iter().map(|way| as_places(way, how));
            value.kids.extend(ways);
        }
        Kind::Arm | Kind::Block => {
            if let Some(last) = value.kids.pop() {
                value.kids.push(as_places(last, how));
            }
        }
        _ => {}
    }
    value
}

/// Whether the value is made on the spot, itself or in one of the ways through it: a part of a
/// text or a list, or what a function gives. No variable can stand for the place of one.
pub(super) fn is_made(n: &Node) -> bool {
    match n.kind {
        Kind::Ref => is_made(&n.kids[0]),
        Kind::If | Kind::Match => n.kids[1..].iter().any(is_made),
        Kind::Arm | Kind::Block => n.kids.last().is_some_and(is_made),
        Kind::Index => super::changes::is_part(n) || is_made(&n.kids[0]),
        Kind::Field => is_made(&n.kids[0]),
        Kind::Call => !matches!(
            &*n.val,
            "panic" | "unreachable" | "todo" | "unimplemented" | "exit"
        ),
        Kind::Str | Kind::StructLit | Kind::ArrayLit | Kind::ArrayRepeat => true,
        _ => false,
    }
}

impl Parser {
    /// How the variable stands for places, if it is one that can come to stand for another.
    pub(super) fn cursor(&self, name: &str) -> Option<&'static str> {
        let mut known = self.cursors.iter().rev();
        known.find(|(n, _)| n == name).map(|(_, how)| *how)
    }

    /// Whether `name` is assigned to in the block that comes next, or lent itself, as
    /// `std::mem::swap(&mut a, &mut b)` does with two references.
    fn gets_another(&self, name: &str) -> (bool, bool) {
        let end = super::traits::closing(&self.toks, self.pos);
        let body = self.toks.get(self.pos..end).unwrap_or_default();
        let is_it = |t: &T| matches!(t, T::Ident(n) if n == name);
        let ends = |t: &T| matches!(t, T::Comma | T::RParen);
        let (mut assigned, mut lent) = (false, false);
        for (i, w) in body.windows(4).enumerate() {
            let [a, b, c, d] = [&w[0].t, &w[1].t, &w[2].t, &w[3].t];
            assigned |= *a != T::Star && is_it(b) && *c == T::Assign;
            lent |= *a == T::Amp && *b == T::Mut && is_it(c) && ends(d);
            // `(a, b) = (b, a);`
            let starts = matches!(a, T::Semi | T::LBrace | T::RBrace) && *b == T::LParen;
            if let Some(places) = starts
                .then(|| self.tuple_assigned(&body[i + 1..]))
                .flatten()
            {
                lent |= places.iter().any(|t| is_it(&t.t));
            }
        }
        (assigned, lent)
    }

    /// The places in `(a, b) = ..`, if that is what the tokens start with.
    fn tuple_assigned<'t>(
        &self,
        toks: &'t [crate::lexer::Token],
    ) -> Option<&'t [crate::lexer::Token]> {
        let mut open = 0;
        for (i, t) in toks.iter().enumerate() {
            match t.t {
                T::LParen => open += 1,
                T::RParen => open -= 1,
                T::Semi | T::LBrace => return None,
                _ => {}
            }
            if open == 0 {
                let is_assigned = toks.get(i + 1).is_some_and(|t| t.t == T::Assign);
                return is_assigned.then(|| &toks[..i]);
            }
        }
        None
    }

    /// The variables that the function whose body comes next begins with: those for the
    /// parameters that get another target in it.
    pub(super) fn own_targets(&mut self) -> Vec<Node> {
        let mut own = Vec::new();
        for p in std::mem::take(&mut self.retargeted) {
            let (assigned, lent) = self.gets_another(&p.name);
            if !assigned && !lent {
                continue;
            }
            let var = Node::new(Kind::Var, &*p.name, vec![]).at(p.span);
            let how = match p.ty {
                // A part of a list that is to change has no other name.
                Ty::Slice(_, true) => continue,
                Ty::Ref(_, true) => Some("&mut"),
                Ty::Ref(Ty::String | Ty::Vec(_), false) | Ty::Slice(..) => None,
                Ty::Ref(inner, false) if lent || is_plain(*inner) => None,
                _ => Some("&"),
            };
            let value = match how {
                Some(how) => {
                    self.cursors.push((p.name.clone(), how));
                    Node::new(Kind::Ref, how, vec![var])
                }
                None => Node::new(Kind::Call, "clone", vec![var]),
            };
            let ty = Node::new(Kind::Type, "_", vec![]).at(p.span);
            own.push(Node::new(Kind::LetMut, p.name, vec![ty, value.at(p.span)]).at(p.span));
        }
        self.tails |= !own.is_empty();
        own
    }
}
