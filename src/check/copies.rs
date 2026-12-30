//! Functions of the library that copy what they are given, used with something that has one
//! owner for good. What they do inside is looked up only for a program that has such types.

use std::collections::HashSet;

use crate::ast::{Kind, Node};
use crate::defs::last_part;
use crate::link::Os;
use crate::lower::takes_values_over;
use crate::names;
use crate::prelude;
use crate::types::Ty;

use super::context::Cx;
use super::Checker;

/// The functions that give one element of a list.
const GIVES_ONE: [&str; 15] = [
    "first",
    "last",
    "get",
    "find",
    "min",
    "max",
    "min_by",
    "max_by",
    "min_by_key",
    "max_by_key",
    "least_by",
    "greatest_by",
    "least_by_key",
    "greatest_by_key",
    "peek",
];

/// Whether the library declares this function.
fn is_of_library(full: &str) -> bool {
    full.starts_with("std::") || full.starts_with("__")
}

impl Checker<'_> {
    /// Reports the calls in a function that would copy what there can be no copy of.
    pub(super) fn copies_of_one(&mut self, f: &Node, cx: &Cx<'_>) {
        if self.sigs.runtime || !self.sigs.has_destructors() {
            return;
        }
        let mut pending = vec![&f.kids[3]];
        while let Some(n) = pending.pop() {
            let goes_on = takes_values_over(n, self.sigs, |n| n.ty.get());
            if let Some((full, args)) = called(n).filter(|_| !goes_on) {
                let copied = self.copied_by(full, args, &mut HashSet::new());
                if let Some(ty) = copied.or_else(|| self.copied_on_the_way(n, full)) {
                    let name = last_part(full).trim_start_matches('_');
                    let instead = match GIVES_ONE.contains(&name) {
                        true => "use the element where it is, as in `list[0].name`, or take it out of the list with `remove`, `pop` or `swap_remove`",
                        false => "write a loop that looks at each, `for x in &list { .. }`, or takes each out of the list, `for x in list { .. }`",
                    };
                    let msg = format!(
                        "`{name}` makes a copy of a `{}`, which has one owner, since it has a function `drop`; {instead}",
                        ty.name()
                    );
                    let path = cx.path_of(n).unwrap_or_default();
                    self.emit("E0201", msg, n.span, path, None);
                }
            }
            let is_part = n.kind == Kind::Index && copies(n);
            let part = n.ty.get().filter(|_| is_part);
            if let Some(ty) = part.and_then(|t| self.sigs.with_drop(t)) {
                let msg = format!(
                    "a part of a list is a copy, and there is none of a `{}`, which has one owner, since it has a function `drop`; use the elements where they are, by their index",
                    ty.name()
                );
                let path = cx.path_of(n).unwrap_or_default();
                self.emit("E0201", msg, n.span, path, None);
            }
            pending.extend(n.kids.iter().rev());
        }
    }

    /// Whether `list.extend(more)` gets a list whose elements have a function `drop`. They go
    /// from one to the other then.
    pub(super) fn hands_over_list<'a>(&mut self, n: &'a Node, full: &str, cx: &mut Cx<'a>) -> bool {
        let is_one = full == "std::vec::append" && self.sigs.has_destructors();
        if !is_one || n.kids.len() != 2 || n.kids[1].kind == Kind::Ref {
            return false;
        }
        let more = self.child(n, 1, cx, |c, a, cx| c.peel(a, None, cx));
        match more.map(|l| cx.resolve(l.ty)) {
            Some(Ty::Vec(elem)) => self.sigs.with_drop(cx.resolve(*elem)).is_some(),
            _ => false,
        }
    }

    /// Reports what a lambda with `move` takes along in Rust and not here, or the other way
    /// round, if it has a function `drop`, which would run at another time. A lambda that is
    /// called where it is leaves here everything where it was. One for a thread takes a whole
    /// value, where Rust takes only the field that is used.
    pub(super) fn goes_with_lambda(&mut self, n: &Node, is_thread: bool, cx: &mut Cx<'_>) {
        for var in cx.mentioned_in(n) {
            let ty = cx.vars[var].ty.map(|t| cx.resolve(t));
            let is_own = |t: &Ty| !matches!(t, Ty::Ref(..) | Ty::Slice(..) | Ty::Fn(..));
            if !ty.filter(is_own).is_some_and(|t| self.sigs.shows_end(t)) {
                continue;
            }
            let name = cx.vars[var].name;
            let mut whole = false;
            let mut fields = Vec::new();
            uses_of(n, name, &mut whole, &mut fields);
            let owns = |n: &&&Node| {
                let ty = n.ty.get().map(|t| cx.resolve(t));
                ty.is_none_or(|t| self.sigs.is_owned(t))
            };
            let owned = fields.iter().find(owns).map(|n| n.val.as_str());
            let msg = match (is_thread, whole, fields.first(), owned) {
                (true, false, Some(field), _) => format!(
                    "the thread uses only `{0}`, and `{name}` has a function `drop`: in Rust `{name}` can stay behind then and go away later than the thread; take `{0}` out of it before, `let part = {0};`, or let the thread have all of it: `let {name} = {name};` as its first statement",
                    field.val
                ),
                (false, ..) if !self.shows_when(var, n, cx) => continue,
                (false, true, ..) => format!(
                    "`{name}` has a function `drop`, and with `move` it would go away with this lambda, which only looks at it here; leave out `move`, and `{name}` goes away at the end of its own block"
                ),
                (false, false, _, Some(field)) => format!(
                    "`{name}` has a function `drop`, and with `move` it can go away with this lambda, which only looks at it here; leave out `move`, or take `{field}` out of it before: `let part = {field};`"
                ),
                _ => continue,
            };
            self.error(cx, "E0408", n, msg, None);
        }
    }

    /// Whether it shows if the variable goes away with the lambda `n` instead of at the end of
    /// its own block. It does not if they are declared in the same block with nothing between
    /// them whose end shows.
    fn shows_when(&self, var: usize, n: &Node, cx: &Cx<'_>) -> bool {
        let shows = |v: usize| {
            let ty = cx.vars[v].ty.map(|t| cx.resolve(t));
            let is_lent = matches!(ty, Some(Ty::Ref(..) | Ty::Slice(..)));
            !is_lent && ty.is_some_and(|t| self.sigs.shows_end(t))
        };
        if cx.scope.iter().any(|v| *v > var && shows(*v)) {
            return true;
        }
        let is_it = |s: &Node| {
            let init = s
                .kids
                .get(1)
                .filter(|_| matches!(s.kind, Kind::Let | Kind::LetMut));
            init.is_some_and(|init| std::ptr::eq(init, n))
        };
        let body = &cx.f.kids[3];
        let mut pending = vec![body];
        while let Some(block) = pending.pop() {
            if let Some(at) = block.kids.iter().position(is_it) {
                let name = cx.vars[var].name;
                let declares = |s: &Node| {
                    matches!(s.kind, Kind::Let | Kind::LetMut | Kind::LetTuple)
                        && names::all(&s.val).any(|own| own == name)
                };
                let is_param = std::ptr::eq(block, body) && var < cx.f.kids[0].kids.len();
                return !is_param && !block.kids[..at].iter().any(declares);
            }
            pending.extend(&block.kids);
        }
        true
    }

    /// What a chain copies that goes through a list which stays where it is.
    fn copied_on_the_way(&self, n: &Node, full: &str) -> Option<Ty> {
        let of_chains = full.strip_prefix("std::iter::")?;
        let list = n.kids.first().filter(|_| of_chains != "of_list")?;
        let stays = list.kind == Kind::Ref || crate::lower::is_place(list);
        let elem = list.ty.get().filter(|_| stays)?.target().element()?;
        self.sigs.with_drop(elem)
    }

    /// What the function `full` of the library copies when its type parameters stand for
    /// `args`, if there can be no copy of that.
    fn copied_by(
        &self,
        full: &'static str,
        args: &'static [Ty],
        seen: &mut HashSet<(&'static str, &'static [Ty])>,
    ) -> Option<Ty> {
        if !is_of_library(full)
            || !args.iter().any(|a| self.sigs.with_drop(*a).is_some())
            || !seen.insert((full, args))
        {
            return None;
        }
        let library = prelude::library(Os::Windows).ok()?;
        let item = library.function(full).ok()??;
        let generics = &self.sigs.function(full)?.generics;
        let mut pending = vec![&item.kids[3]];
        while let Some(n) = pending.pop() {
            if copies(n) {
                let ty = n.ty.get().map(|t| t.subst(generics, args));
                if let Some(one) = ty.and_then(|t| self.sigs.with_drop(t)) {
                    return Some(one);
                }
            }
            if let Some((full, own)) = called(n) {
                let own: Vec<Ty> = own.iter().map(|t| t.subst(generics, args)).collect();
                if let Some(one) = self.copied_by(full, Ty::leak_all(&own), seen) {
                    return Some(one);
                }
            }
            pending.extend(&n.kids);
        }
        None
    }
}

/// The function that a node names or calls, with its type arguments.
fn called(n: &Node) -> Option<(&'static str, &'static [Ty])> {
    match n.target.get() {
        Some(Ty::Named(full, args)) if matches!(n.kind, Kind::Call | Kind::Var) => {
            Some((full, args))
        }
        _ => None,
    }
}

/// Whether the node itself makes a copy of what it is about.
fn copies(n: &Node) -> bool {
    match n.kind {
        Kind::Call => matches!(n.val.as_str(), "clone" | ".clone"),
        Kind::Index => n.kids[1].kind == Kind::Range && !super::is_lent_part(n),
        _ => false,
    }
}

/// Collects the fields of the variable `name` that are used below `n`, and notes whether it is
/// used as a whole somewhere.
fn uses_of<'n>(n: &'n Node, name: &str, whole: &mut bool, fields: &mut Vec<&'n Node>) {
    if n.kind == Kind::Var {
        match n.val.split_once('.') {
            Some((root, _)) if root == name => fields.push(n),
            None if n.val == name => *whole = true,
            _ => {}
        }
    }
    for k in &n.kids {
        uses_of(k, name, whole, fields);
    }
}
