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

use super::{habits, scopes, Parser, R};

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
    /// The value of `let mut name = value;`: with a variable that is a `&mut` it is that place
    /// if the new variable gets another one later or `*name` is changed. Otherwise it can be a
    /// copy of what is there. `*value`, for which `is_there` stands, always is one, and says so
    /// where the variable alone would be the place.
    pub(super) fn moves_from(&self, name: &str, value: Node, is_there: bool) -> Node {
        let var = match value.kind {
            Kind::Unary if value.val == "*" => &value.kids[0],
            _ => &value,
        };
        let known = self.lent_as(&var.val);
        let Some(ty) = known.filter(|_| var.kind == Kind::Var) else {
            return value;
        };
        let is_lent = |n: &str| self.lent_as(n).is_some();
        let pieces = self.meant_later(name);
        let mut threes = pieces.iter().flat_map(|piece| piece.windows(3));
        let changes_target = threes.any(|w| match [&w[0].t, &w[1].t, &w[2].t] {
            [T::Ident(n), T::Assign, T::Amp] => n == name,
            [T::Ident(n), T::Assign, T::Ident(other)] => n == name && is_lent(other),
            [T::Amp, T::Mut, T::Ident(n)] => n == name,
            _ => false,
        });
        let is_place = match ty {
            Some(ty) if is_plain(ty) => self.is_changed_there(name),
            _ => changes_target || self.is_changed_there(name),
        };
        let span = value.span;
        match (is_place, is_there) {
            (false, _) => value,
            (true, true) => Node::new(Kind::Call, "clone", vec![value]).at(span),
            (true, false) => as_places(value, "&mut"),
        }
    }

    /// The names with a `*` before them in `(*a, *b) = ..`, if that comes next.
    pub(super) fn starred_in_tuple(&self) -> Vec<String> {
        if *self.peek() != T::LParen || self.known.is_empty() {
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
            let is_lent = is_place(v);
            self.declares_name(
                name,
                is_lent.then_some(None),
                (is_lent && is_mut).then_some("&mut"),
            );
            let kind = if is_mut { Kind::LetMut } else { Kind::Let };
            let ty = Node::new(Kind::Type, "_", vec![]).at(v.span);
            Node::new(kind, name, vec![ty, v.clone()]).at(span)
        });
        let each = each.collect();
        self.tails = true;
        Some(each)
    }

    /// Whether `self = &self;` or `self = &mut self;` comes next. After a `let mut` that is how
    /// the variable is written that `own_target` makes for a `mut self: &Self`.
    pub(super) fn is_self_again(&self) -> bool {
        let ahead = self.toks[self.pos..].iter().take(6).map(|t| &t.t);
        let ahead: Vec<&T> = ahead.collect();
        let is_self = |t: &T| matches!(t, T::Ident(w) if w == "self");
        match ahead.as_slice() {
            [own, T::Assign, T::Amp, T::Mut, of, T::Semi]
            | [own, T::Assign, T::Amp, of, T::Semi, ..] => is_self(own) && is_self(of),
            _ => false,
        }
    }

    /// Whether a call of `name` is one of `std::mem::swap`, and not of a function that the
    /// program has itself.
    pub(super) fn is_swap(&self, name: &str) -> bool {
        matches!(name, "std::mem::swap" | "core::mem::swap" | "mem::swap")
            || name == "swap" && self.imported.contains(&"swap")
    }

    /// `std::mem::swap(&mut a, &mut b)` for two such variables.
    pub(super) fn targets_swapped(&self, args: &[Node], span: Span) -> R<Option<Node>> {
        let lent = |n: &Node| {
            let is_lent = n.kind == Kind::Ref && n.val == "&mut";
            is_lent.then(|| n.kids[0].clone())
        };
        let is_one = |n: &Node| n.kind == Kind::Var && self.cursor(&n.val) == Some("&mut");
        let [Some(own), Some(other)] = [args.first(), args.get(1)].map(|n| n.and_then(lent)) else {
            return Ok(None);
        };
        match (is_one(&own), is_one(&other)) {
            (true, true) => {
                let gets = Gets::Target;
                let both = vec![(own.clone(), other.clone(), gets), (other, own, gets)];
                Ok(Some(all_at_once(both, span)))
            }
            // `std::mem::swap(&mut a, &mut { next })`: what has no name cannot be a `&mut` here.
            (true, false) | (false, true)
                if !habits::is_place(&own) || !habits::is_place(&other) =>
            {
                let name = if is_one(&own) { own.val } else { other.val };
                let msg = format!("`{name}` is a `&mut` and changes places only with another variable that is one; give it another place by an assignment, `{name} = &mut place;`");
                self.err("E0002", msg)
            }
            _ => Ok(None),
        }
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
        let pieces = scopes::meant(body, name).into_iter();
        pieces.fold((false, false), |(assigned, lent), piece| {
            let (also_assigned, also_lent) = self.gets_another_in(piece, name);
            (assigned || also_assigned, lent || also_lent)
        })
    }

    fn gets_another_in(&self, body: &[crate::lexer::Token], name: &str) -> (bool, bool) {
        let is_it = |t: &T| matches!(t, T::Ident(n) if n == name);
        let ends = |t: &T| matches!(t, T::Comma | T::RParen);
        let (mut assigned, mut lent) = (false, false);
        for (i, w) in body.windows(4).enumerate() {
            let [a, b, c, d] = [&w[0].t, &w[1].t, &w[2].t, &w[3].t];
            assigned |= !matches!(a, T::Star | T::Let | T::Mut) && is_it(b) && *c == T::Assign;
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
        self.known.clear();
        for p in &params.kids {
            if let Some(Ty::Ref(inner, true)) = p.kids[0].ty.get() {
                self.declares_name(&p.val, Some(Some(*inner)), None);
            }
        }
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
                self.declares_name(&p.name, self.lent_as(&p.name), Some(how));
                Node::new(Kind::Ref, how, vec![var])
            }
            None => Node::new(Kind::Call, "clone", vec![var]),
        };
        let ty = Node::new(Kind::Type, "_", vec![]).at(p.span);
        Some(Node::new(Kind::LetMut, p.name, vec![ty, value.at(p.span)]).at(p.span))
    }
}
