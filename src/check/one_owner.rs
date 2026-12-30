//! Functions of the library that copy what they are given, used with something that has one
//! owner for good. What they do inside is looked up only for a program that has such types.

use std::collections::HashSet;

use crate::ast::{Kind, Node};
use crate::defs::last_part;
use crate::link::Os;
use crate::names;
use crate::prelude;
use crate::types::Ty;

use super::context::Cx;
use super::places::{Looked, Movable, Spot};
use super::taken_over::{looks_only, takes_values_over};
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
    /// Why a value of this type has one owner.
    fn why_one(&self, ty: Ty) -> &'static str {
        match self.sigs.copier(ty) {
            Some(_) => "`clone` of its own that does more than to copy",
            None => "function `drop`",
        }
    }

    /// Reports the calls in a function that would copy what there can be no copy of.
    pub(super) fn copies_of_one(&mut self, f: &Node, cx: &Cx<'_>) {
        if self.sigs.runtime || !self.sigs.has_destructors() {
            return;
        }
        let mut pending = vec![&f.kids[3]];
        while let Some(n) = pending.pop() {
            if let Some(part) = looked_at(n) {
                pending.extend(part.kids.iter().rev());
                continue;
            }
            if looks_only(n, self.sigs, &mut pending) {
                continue;
            }
            let goes_on = takes_values_over(n, self.sigs, &|n: &Node| n.ty.get());
            // A list that was made on the spot is handed on as it is.
            let is_whole = n.kids.first().is_some_and(|k| k.kind == Kind::Call);
            let is_same = |full: &str| full == "std::vec::to_vec" && is_whole;
            if let Some((full, args)) = called(n).filter(|(f, _)| !goes_on && !is_same(f)) {
                let copied = self.copied_by(full, args, &mut HashSet::new());
                let copied = copied.or_else(|| self.copied_to_list(n, full));
                if let Some(ty) = copied.or_else(|| self.copied_on_the_way(n, full)) {
                    let name = last_part(full).trim_start_matches('_');
                    let instead = match GIVES_ONE.contains(&name) {
                        true => "use the element where it is, as in `list[0].name`, or take it out of the list with `remove`, `pop` or `swap_remove`",
                        false => "write a loop that looks at each, `for x in &list { .. }`, or takes each out of the list, `for x in list { .. }`",
                    };
                    let msg = format!(
                        "`{name}` makes a copy of a `{}`, which has one owner, since it has a {}; {instead}",
                        ty.name(),
                        self.why_one(ty)
                    );
                    let path = cx.path_of(n).unwrap_or_default();
                    self.emit("E0201", msg, n.span, path, None);
                }
            }
            let is_part = n.kind == Kind::Index && copies(n);
            let part = n.ty.get().filter(|_| is_part);
            if let Some(ty) = part.and_then(|t| self.sigs.with_drop(t)) {
                let msg = format!(
                    "a part of a list is a copy, and there is none of a `{}`, which has one owner, since it has a {}; use the elements where they are, by their index",
                    ty.name(),
                    self.why_one(ty)
                );
                let path = cx.path_of(n).unwrap_or_default();
                self.emit("E0201", msg, n.span, path, None);
            }
            pending.extend(n.kids.iter().rev());
        }
    }

    /// What a loop takes out of a collection that it takes over, one after the other, if it
    /// shows when each of them goes away: the values, or the keys and the values of a map.
    pub(super) fn goes_apart(&self, items: &Looked, lent: bool, cx: &Cx<'_>) -> Option<(Ty, Ty)> {
        let is_own = |s: &Spot| s.movable == Movable::Yes;
        let is_there = |(v, path): (usize, &str)| cx.holder(v, path).is_none();
        if lent
            || !self.sigs.has_destructors()
            || !items.spot.as_ref().is_none_or(is_own)
            || !items.var_and_path().is_none_or(is_there)
        {
            return None;
        }
        let Ty::Named(name, types) = cx.resolve(items.ty) else {
            return None;
        };
        let (key, value) = match (name, types) {
            ("deque" | "BTreeSet", [value]) => (Ty::I64, *value),
            ("map" | "BTreeMap", [key, value]) => (*key, *value),
            _ => return None,
        };
        let [key, value] = [key, value].map(|t| cx.resolve(t));
        [key, value]
            .iter()
            .any(|t| self.sigs.shows_end(*t))
            .then_some((key, value))
    }

    /// The function that lends an element of a list, where `full` would give a copy of it and
    /// there is none. A list that was made on the spot is taken apart instead.
    pub(super) fn only_seen(
        &self,
        n: &Node,
        full: &str,
        list: Option<&Looked>,
        cx: &Cx<'_>,
    ) -> Option<String> {
        const LENT: [&str; 18] = [
            "first",
            "last",
            "get",
            "nth",
            "find",
            "filter",
            "enumerate",
            "rev",
            "greatest_by_key",
            "least_by_key",
            "max_by_key",
            "min_by_key",
            "max_by",
            "min_by",
            "greatest_by",
            "least_by",
            "skip",
            "take",
        ];
        let list = list.filter(|_| self.sigs.has_destructors())?;
        let of_list = full.strip_prefix("std::vec::");
        let is_one = match of_list {
            Some(function) => LENT.contains(&function),
            None => matches!(
                full,
                "std::map::get"
                    | "std::BTreeMap::get"
                    | "std::map::values"
                    | "std::BTreeMap::values"
                    | "std::deque::get"
                    | "std::deque::front"
                    | "std::deque::back"
            ),
        };
        if !is_one {
            return None;
        }
        // What a function for lists gave can be values that nobody else has.
        let is_place = n.kids.first().is_some_and(|k| {
            let k = if k.kind == Kind::Ref { &k.kids[0] } else { k };
            let is_made = match k.kind {
                Kind::Call => self.is_of_program(&k.val, cx),
                kind => kind == Kind::ArrayLit,
            };
            crate::lower::is_place(k) || is_made
        });
        let elem = match cx.resolve(list.ty).target() {
            Ty::Named("deque", [elem]) if full == "std::vec::get" => {
                self.has_place(cx.resolve(*elem)).then_some(())?;
                return Some("std::deque::get_seen".to_string());
            }
            Ty::Named(_, types) if of_list.is_none() => types.last().copied(),
            ty => ty.element(),
        };
        let elem = cx.resolve(elem.filter(|_| is_place)?);
        self.has_place(elem).then(|| format!("{full}_seen"))
    }

    /// Whether the place of an element stands for it because there is no copy.
    fn has_place(&self, elem: Ty) -> bool {
        self.sigs.with_drop(elem).is_some()
    }

    /// Whether a function for lists goes through one of places that `only_seen` made: the
    /// elements have a function `drop`, so nobody can have copies of them instead.
    pub(super) fn goes_through_places(&self, full: &str, ty: Ty) -> bool {
        const GO_THROUGH: [&str; 34] = [
            "all",
            "any",
            "chain",
            "count",
            "enumerate",
            "filter",
            "filter_map",
            "find",
            "find_map",
            "first",
            "flat_map",
            "fold",
            "for_each",
            "get",
            "greatest_by",
            "greatest_by_key",
            "is_empty",
            "last",
            "least_by",
            "least_by_key",
            "map",
            "max_by",
            "max_by_key",
            "min_by",
            "min_by_key",
            "nth",
            "position",
            "rev",
            "skip",
            "skip_while",
            "step_by",
            "take",
            "take_while",
            "zip",
        ];
        let function = full.strip_prefix("std::vec::");
        function.is_some_and(|f| GO_THROUGH.contains(&f))
            && self.sigs.with_drop(ty.target()).is_some()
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
            // Nothing can be taken out of what has a function `drop` itself, so Rust takes all
            // of it for a field that is no copy.
            let has_drop = ty.is_some_and(|t| self.sigs.destructor(t).is_some());
            let msg = match (is_thread, whole, fields.first(), owned) {
                (true, false, _, Some(_)) if has_drop => continue,
                (true, false, Some(_), Some(field)) => format!(
                    "the thread uses only `{field}`, and `{name}` has values with a function `drop` in it: in Rust the rest of `{name}` can stay behind then and go away later than the thread; let the thread have all of it: `let {name} = {name};` as its first statement"
                ),
                (true, false, Some(field), None) => format!(
                    "the thread uses only `{0}`, which is copied, and `{name}` has a function `drop`: in Rust `{name}` stays behind then and goes away later than the thread; take `{0}` out of it before, `let part = {0};`, or let the thread have all of it: `let {name} = {name};` as its first statement",
                    field.val
                ),
                (false, ..) if !self.shows_when(var, n, cx) => continue,
                (false, true, ..) => format!(
                    "`{name}` has a function `drop`, and with `move` it would go away with this lambda, which only looks at it here; leave out `move`, and `{name}` goes away at the end of its own block"
                ),
                (false, false, _, Some(_)) if has_drop => format!(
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

    /// What is copied into a list because a function for lists looks at something else.
    fn copied_to_list(&self, n: &Node, full: &str) -> Option<Ty> {
        let params = &self.sigs.function(full)?.params;
        let lists = n.kids.iter().zip(params);
        let mut lists = lists.filter(|(_, p)| matches!(p, Ty::Slice(..)));
        lists.find_map(|(k, _)| {
            let ty = k.ty.get()?.target();
            let is_other = matches!(ty, Ty::Named("deque" | "BTreeSet" | "map" | "BTreeMap", _));
            self.sigs.with_drop(ty).filter(|_| is_other)
        })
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
        // Rust calls `clone` there as well.
        let is_told = matches!(full, "std::arc::make_mut" | "std::arc::unwrap_or_clone");
        if !is_of_library(full)
            || is_told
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

/// The part of a list that a variable comes to stand for, which is no copy of what is in it:
/// `let mut rest = &list[1..];` and `rest = &rest[1..];`
fn looked_at(n: &Node) -> Option<&Node> {
    let value = match (n.kind, n.target.get(), n.ty.get()) {
        (Kind::LetMut, Some(Ty::Named(super::OF_PARTS, _)), _) => &n.kids[1],
        (Kind::Assign, _, Some(Ty::Ref(..))) => &n.kids[0],
        _ => return None,
    };
    let part = value.kids.first().filter(|_| value.kind == Kind::Ref)?;
    super::places::is_part(part).then_some(part)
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
