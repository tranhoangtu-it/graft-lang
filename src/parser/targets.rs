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

use super::{habits, Parser, R};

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
        Kind::Var => false,
        Kind::Ref | Kind::Try => is_made(&n.kids[0]),
        Kind::If | Kind::Match => n.kids[1..].iter().any(is_made),
        Kind::Arm | Kind::Block => n.kids.last().is_some_and(is_made),
        Kind::Index => super::changes::is_part(n) || is_made(&n.kids[0]),
        Kind::Field => is_made(&n.kids[0]),
        // Another look at the same place.
        Kind::Call if matches!(&*n.val, ".as_ref" | ".as_deref" | ".iter" | ".iter_mut") => {
            is_made(&n.kids[0])
        }
        Kind::Call => !matches!(
            &*n.val,
            "panic" | "unreachable" | "todo" | "unimplemented" | "exit"
        ),
        _ => crate::ast::is_value(n),
    }
}

/// What one of several places gets at once.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Gets {
    /// The variable stands for a place and gets another one.
    Target,
    /// What the variable stands for changes: `*a`.
    There,
    /// A value like any other.
    Value,
}

/// `(a, b) = (b, a);` and `std::mem::swap(&mut a, &mut b)` where `a` or `b` is a `&mut`:
/// the variables get the targets, and nothing that they stand for changes. All of the values
/// come first.
pub(super) fn all_at_once(all: Vec<(Node, Node, Gets)>, span: Span) -> Node {
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let mentions = super::lengths::mentions;
    let any_taken = |end: &str| {
        let mut names =
            (1..=all.len()).flat_map(|i| [format!("next_{i}{end}"), format!("value_{i}{end}")]);
        names.any(|name| {
            all.iter()
                .any(|(p, v, _)| mentions(p, &name) || mentions(v, &name))
        })
    };
    let mut end = String::new();
    while any_taken(&end) {
        end.push('_');
    }
    let (mut first, mut then) = (Vec::new(), Vec::new());
    for (i, (place, value, gets)) in all.into_iter().enumerate() {
        let (name, value) = match gets {
            Gets::Target => (format!("next_{}{end}", i + 1), as_places(value, "&mut")),
            _ => (format!("value_{}{end}", i + 1), value),
        };
        let unknown = new(Kind::Type, "_", vec![]);
        first.push(new(Kind::Let, &name, vec![unknown, value]));
        let value = new(Kind::Var, &name, vec![]);
        then.push(match (place.kind, gets) {
            (_, Gets::Target) => new(Kind::Assign, &place.val, vec![as_places(value, "&mut")]),
            (Kind::Var, Gets::Value) => new(Kind::Assign, &place.val, vec![value]),
            _ => new(Kind::AssignIndex, "", vec![place, value]),
        });
    }
    first.extend(then);
    let body = new(Kind::Block, "", first);
    let arm = new(Kind::Arm, "", vec![new(Kind::Pattern, "_", vec![]), body]);
    new(Kind::Match, "", vec![new(Kind::Int, "0", vec![]), arm])
}

/// Every `(a, b) = (b, a);` in `n` as said there, if one of the places is such a variable.
/// `is_one` says which are.
pub(super) fn tuples_of_targets(n: &mut Node, is_one: &dyn Fn(&str) -> bool) {
    n.kids.iter_mut().for_each(|k| tuples_of_targets(k, is_one));
    if n.kind != Kind::AssignTuple {
        return;
    }
    let Some((value, places)) = n.kids.split_last() else {
        return;
    };
    let is_target = |p: &Node| p.kind == Kind::Var && is_one(&p.val);
    let is_tuple = value.kind == Kind::StructLit && value.kids.len() == places.len();
    if !is_tuple || !places.iter().any(is_target) {
        return;
    }
    let all = places.iter().zip(&value.kids).map(|(place, part)| {
        let gets = match is_target(place) {
            true => Gets::Target,
            false => Gets::Value,
        };
        (place.clone(), part.kids[0].clone(), gets)
    });
    let comments = std::mem::take(&mut n.comments);
    *n = all_at_once(all.collect(), n.span).with_comments(comments);
}

impl Parser {
    /// How the variable stands for places, if it is one that can come to stand for another.
    pub(super) fn cursor(&self, name: &str) -> Option<&'static str> {
        let mut known = self.cursors.iter().rev();
        known.find(|(n, _)| n == name).map(|(_, how)| *how)
    }

    /// The value of `let mut name = value;`: with a variable that is a `&mut` it is that place
    /// if the new variable gets another one later or `*name` is changed. Otherwise it can be a
    /// copy of what is there.
    pub(super) fn moves_from(&self, name: &str, value: Node) -> Node {
        let is_lent = |n: &str| self.lent.iter().rev().find(|(own, _)| own == n);
        let Some((_, ty)) = is_lent(&value.val).filter(|_| value.kind == Kind::Var) else {
            return value;
        };
        let rest = &self.toks[self.pos..];
        let end = rest.iter().position(|t| t.t == T::Fn).unwrap_or(rest.len());
        let rest = &rest[..end];
        let changes_target = rest.windows(3).any(|w| match [&w[0].t, &w[1].t, &w[2].t] {
            [T::Ident(n), T::Assign, T::Amp] => n == name,
            [T::Ident(n), T::Assign, T::Ident(other)] => n == name && is_lent(other).is_some(),
            [T::Amp, T::Mut, T::Ident(n)] => n == name,
            _ => false,
        });
        let is_place = match ty {
            Some(ty) if is_plain(*ty) => self.is_changed_there(name),
            _ => changes_target || self.is_changed_there(name),
        };
        match is_place {
            true => as_places(value, "&mut"),
            false => value,
        }
    }

    /// The names with a `*` before them in `(*a, *b) = ..`, if that comes next.
    pub(super) fn starred_in_tuple(&self) -> Vec<String> {
        if *self.peek() != T::LParen || self.cursors.is_empty() {
            return Vec::new();
        }
        let places = self
            .tuple_assigned(&self.toks[self.pos..])
            .unwrap_or_default();
        let starred = places.windows(2).filter_map(|w| match [&w[0].t, &w[1].t] {
            [T::Star, T::Ident(name)] => Some(name.clone()),
            _ => None,
        });
        starred.collect()
    }

    /// `(*a, *b) = (*b, *a);` where one of the places is what a `&mut` stands for, which the
    /// tree cannot say of a tuple. `starred` are the names with a `*` before them. Without one
    /// the variables themselves get other targets, see `settle`.
    pub(super) fn tuple_of_places(
        &self,
        starred: &[String],
        target: &Node,
        value: &Node,
        span: Span,
    ) -> R<Option<Node>> {
        let is_one = |n: &Node| n.kind == Kind::Var && self.cursor(&n.val) == Some("&mut");
        let is_there = |n: &Node| is_one(n) && starred.contains(&n.val);
        if !target.kids.iter().any(|part| is_there(&part.kids[0])) {
            return Ok(None);
        }
        if value.kind != Kind::StructLit || value.kids.len() != target.kids.len() {
            let msg = "what a `&mut` stands for changes in a statement of its own: `*at = value;`";
            return self.err("E0002", msg.to_string());
        }
        let parts = target.kids.iter().zip(&value.kids);
        let all = parts.map(|(place, value)| {
            let place = place.kids[0].clone();
            let gets = match (is_one(&place), is_there(&place)) {
                (_, true) => Gets::There,
                (true, _) => Gets::Target,
                _ => Gets::Value,
            };
            (place, value.kids[0].clone(), gets)
        });
        Ok(Some(all_at_once(all.collect(), span)))
    }
    /// `let (mut a, mut b) = (&mut x, &mut y);` as one `let` for each, so that they are
    /// variables like others that stand for places. `None` for anything else.
    pub(super) fn targets_apart(
        &mut self,
        names: &str,
        value: &Node,
        span: Span,
    ) -> Option<Vec<Node>> {
        let parts = crate::names::parts(names).filter(|_| !crate::names::is_list(names))?;
        let is_place = |v: &Node| v.kind == Kind::Ref && v.val == "&mut";
        let values: Vec<&Node> = value.kids.iter().filter_map(|k| k.kids.first()).collect();
        let is_tuple = value.kind == Kind::StructLit && crate::types::is_tuple(&value.val);
        let moves = |(part, v): (&&str, &&Node)| part.starts_with("mut ") && is_place(v);
        let fits = is_tuple
            && values.len() == parts.len()
            && parts.iter().zip(&values).any(moves)
            && parts.iter().all(|p| crate::names::parts(p).is_none());
        let is_free = |(i, v): (usize, &&Node)| {
            let before = parts[..i].iter().map(|p| crate::names::variable(p).0);
            !before
                .into_iter()
                .any(|name| super::lengths::mentions(v, name))
        };
        if !fits || !values.iter().enumerate().all(is_free) {
            return None;
        }
        let each = parts.iter().zip(values).map(|(part, v)| {
            let (name, is_mut) = crate::names::variable(part);
            if is_place(v) {
                self.lent.push((name.to_string(), None));
                if is_mut {
                    self.cursors.push((name.to_string(), "&mut"));
                }
            }
            let kind = if is_mut { Kind::LetMut } else { Kind::Let };
            let ty = Node::new(Kind::Type, "_", vec![]).at(v.span);
            Node::new(kind, name, vec![ty, v.clone()]).at(span)
        });
        let each = each.collect();
        self.tails = true;
        Some(each)
    }

    /// `std::mem::swap(&mut a, &mut b)` for two such variables.
    pub(super) fn targets_swapped(&self, args: &[Node], span: Span) -> Option<Node> {
        let is_one = |n: &Node| {
            n.kind == Kind::Ref
                && n.val == "&mut"
                && n.kids[0].kind == Kind::Var
                && self.cursor(&n.kids[0].val) == Some("&mut")
        };
        let [a, b] = args else {
            return None;
        };
        let (own, other) = (a.kids.first()?.clone(), b.kids.first()?.clone());
        (is_one(a) && is_one(b)).then(|| {
            let gets = Gets::Target;
            all_at_once(
                vec![(own.clone(), other.clone(), gets), (other, own, gets)],
                span,
            )
        })
    }

    /// `std::mem::replace(&mut a, place)` and `std::mem::take(&mut a)` for such a variable give
    /// its target and leave another, where the functions here change what is there.
    pub(super) fn not_a_target(&self, function: &str, args: &[Node]) -> R<()> {
        let is_known = function.ends_with("mem::replace") || function.ends_with("mem::take");
        let own = args.first().filter(|a| a.kind == Kind::Ref && is_known);
        let own = own.map(|a| &a.kids[0]).filter(|n| n.kind == Kind::Var);
        match own.filter(|n| self.cursor(&n.val) == Some("&mut")) {
            Some(n) => {
                let msg = format!("`{0}` is a `&mut` and gets another place by an assignment, `{0} = &mut place;`; what stands there now is changed with `{function}({0}, ..)`", n.val);
                self.err("E0002", msg)
            }
            None => Ok(()),
        }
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
    pub(super) fn own_targets(&mut self, params: &Node) -> Vec<Node> {
        let mut own = Vec::new();
        let lent = params.kids.iter().filter_map(|p| match p.kids[0].ty.get() {
            Some(Ty::Ref(inner, true)) => Some((p.val.clone(), Some(*inner))),
            _ => None,
        });
        self.lent = lent.collect();
        for p in std::mem::take(&mut self.retargeted) {
            own.extend(self.own_target(p));
        }
        self.tails |= !own.is_empty();
        own
    }

    /// The same for the parameters of a function without a name, which need not say their types.
    pub(super) fn own_variables(&mut self, params: &mut [Node]) -> Vec<Node> {
        let mut own = Vec::new();
        for p in params {
            let Some(name) = p.val.strip_prefix("mut ").map(str::to_string) else {
                continue;
            };
            let ty = p.kids.first().and_then(|t| t.ty.get());
            let is_lent = matches!(ty, Some(Ty::Ref(..) | Ty::Slice(..)));
            if !is_lent && (ty.is_some() || !self.gets_another(&name).0) {
                continue;
            }
            let made = match ty {
                Some(ty) => {
                    let (name, span) = (name.clone(), p.span);
                    self.own_target(Own { name, ty, span })
                }
                None => {
                    let var = Node::new(Kind::Var, &*name, vec![]).at(p.span);
                    let ty = Node::new(Kind::Type, "_", vec![]).at(p.span);
                    Some(Node::new(Kind::LetMut, &*name, vec![ty, var]).at(p.span))
                }
            };
            if made.is_some() {
                p.val = name;
            }
            own.extend(made);
        }
        self.tails |= !own.is_empty();
        own
    }

    /// The variable for one of them, if it gets another target in the block that comes next.
    fn own_target(&mut self, p: Own) -> Option<Node> {
        let (assigned, lent) = self.gets_another(&p.name);
        if !assigned && !lent {
            return None;
        }
        let var = Node::new(Kind::Var, &*p.name, vec![]).at(p.span);
        let how = match p.ty {
            // A part of a list that is to change has no other name.
            Ty::Slice(_, true) => return None,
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
        Some(Node::new(Kind::LetMut, p.name, vec![ty, value.at(p.span)]).at(p.span))
    }
}
