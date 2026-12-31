//! Places that are lent on: `&mut place` as a value. A function can return one, or an
//! `option` of one, when the place is in what it was lent itself. Whoever gets it looks into
//! the arguments of the call as long as it is used.

use crate::ast::{Kind, Node};
use crate::defs::Signatures;
use crate::types::{is_entry, Ty};

use super::context::{bound_in, Cx, Held};
use super::places::{Looked, Movable, Spot, Writable};
use super::Checker;

/// What to say about a place in a list or a map.
pub(super) const KEPT: &str = "a place that was lent cannot be kept in a list or a map; keep the values themselves, or their positions";

/// Whether a value of this type is, or has in it, a place that was lent.
pub(super) fn has_place(ty: Ty) -> bool {
    match ty {
        Ty::Ref(..) => true,
        Ty::Vec(e) => has_place(*e),
        Ty::Named(_, args) => args.iter().any(|a| has_place(*a)),
        _ => false,
    }
}

/// Whether a list or another type that keeps its values has places in it.
pub(super) fn keeps_place(ty: Ty) -> bool {
    ty.any(&mut |t| match t {
        Ty::Vec(e) => has_place(*e),
        Ty::Named(name, args) => {
            !matches!(name, "option" | "result")
                && !is_entry(name)
                && !crate::types::is_tuple(name)
                && args.iter().any(|a| has_place(*a))
        }
        _ => false,
    })
}

/// Whether the node names a place.
fn is_place(n: &Node) -> bool {
    matches!(n.kind, Kind::Var | Kind::Field | Kind::Index | Kind::Ref)
}

/// Adds the variables that a place, or the ways through an `if` or a `match` that end in one,
/// can be in.
fn roots<'n>(n: &'n Node, found: &mut Vec<&'n str>) {
    match n.kind {
        Kind::Var => {
            let name = n.val.split('.').next().unwrap_or(&n.val);
            if !found.contains(&name) {
                found.push(name);
            }
        }
        Kind::Field | Kind::Index | Kind::Ref | Kind::Try | Kind::Unary => {
            roots(&n.kids[0], found);
        }
        Kind::If | Kind::Match => n.kids[1..].iter().for_each(|way| roots(way, found)),
        Kind::Arm | Kind::Block => n
            .kids
            .iter()
            .last()
            .into_iter()
            .for_each(|k| roots(k, found)),
        // `list.get_mut(i).unwrap()`
        Kind::Call if n.val.starts_with('.') => {
            n.kids.iter().take(1).for_each(|k| roots(k, found));
        }
        _ => {}
    }
}

/// Adds the variables in which the places are that the variable `name` gets in `n`.
fn assigned_to<'n>(n: &'n Node, name: &str, found: &mut Vec<&'n str>) {
    if n.kind == Kind::Assign && n.val == name {
        roots(&n.kids[0], found);
    }
    n.kids.iter().for_each(|k| assigned_to(k, name, found));
}

/// The note on a variable that comes to stand for parts of lists or texts.
pub(crate) const OF_PARTS: &str = "variable for parts";

/// Whether the value is `&list[1..]`, itself or in one of the ways through it.
pub(super) fn is_look(n: &Node) -> bool {
    let mut ends = Vec::new();
    crate::ast::ends_of(n, &mut ends);
    ends.iter().any(|end| {
        let is_ref = end.kind == Kind::Ref && end.val == "&";
        is_ref && super::places::is_part(&end.kids[0]) || crate::ast::is_empty_part(end)
    })
}

/// Whether the variable that is declared by `s` stands for a part of a list or of a text, now
/// or later in the function.
pub(super) fn gets_part(s: &Node, cx: &Cx<'_>) -> bool {
    fn assigned(n: &Node, name: &str) -> bool {
        n.kind == Kind::Assign && n.val == name && is_look(&n.kids[0])
            || n.kids.iter().any(|k| assigned(k, name))
    }
    let body = cx.f.kids.get(3);
    is_look(&s.kids[1]) || body.is_some_and(|body| assigned(body, &s.val))
}

/// Notes that each way through `n` that has a value gives a part.
fn note_part(n: &Node) {
    if matches!(n.kind, Kind::If | Kind::Match) {
        n.target.set(Ty::named(OF_PARTS));
        n.kids[1..].iter().for_each(note_part);
    } else if matches!(n.kind, Kind::Arm | Kind::Block) {
        n.kids.last().into_iter().for_each(note_part);
    }
}

/// Whether a block gives several variables that stand for places others at once, as for
/// `std::mem::swap(&mut a, &mut b)`: `{ let x = &mut a; let y = &mut b; a = &mut y; b = &mut x; }`
fn moves_at_once(block: &Node) -> bool {
    let first = block.kids.iter().position(|s| s.kind != Kind::Let);
    let (kept, moved) = block.kids.split_at(first.unwrap_or(0));
    let is_kept = |name: &str| kept.iter().any(|s| s.val == name);
    block.kind == Kind::Block
        && !kept.is_empty()
        && moved.iter().all(|s| {
            let value = s.kids.last();
            let value = value.map(|v| if v.kind == Kind::Ref { &v.kids[0] } else { v });
            matches!(s.kind, Kind::Assign | Kind::AssignIndex)
                && value.is_some_and(|v| v.kind == Kind::Var && is_kept(&v.val))
        })
}

/// The variable whose place `name` keeps in such a block, which that variable gives up there.
fn given_up<'n>(block: &'n Node, name: &str) -> Option<&'n str> {
    let kept = block
        .kids
        .iter()
        .find(|s| s.kind == Kind::Let && s.val == name)?;
    let of = match &kept.kids[1] {
        value if value.kind == Kind::Ref && value.kids[0].kind == Kind::Var => &value.kids[0].val,
        _ => return None,
    };
    let is_moved = |s: &Node| s.kind == Kind::Assign && s.val == *of;
    (moves_at_once(block) && block.kids.iter().any(is_moved)).then_some(of)
}

/// Adds the variables that a loop, a pattern or a `let` in `n` makes `name` of, and to `gave`
/// those that gave up their place for it.
fn made_of<'n>(n: &'n Node, name: &str, found: &mut Vec<&'n str>, gave: &mut Vec<&'n str>) {
    let binds = |text: &str| crate::names::all(text).any(|n| n == name);
    if let Some(of) = given_up(n, name) {
        if !gave.contains(&of) {
            gave.push(of);
        }
        return;
    }
    match n.kind {
        Kind::ForEach => {
            let (first, second) = crate::names::of_loop(&n.val);
            if first.is_some_and(binds) || binds(second) {
                roots(&n.kids[0], found);
            }
        }
        Kind::Let | Kind::LetMut | Kind::LetTuple if binds(&n.val) => roots(&n.kids[1], found),
        Kind::Match if n.kids[1..].iter().any(|a| bound_in(a).any(|n| n == name)) => {
            roots(&n.kids[0], found);
        }
        _ => {}
    }
    n.kids.iter().for_each(|k| made_of(k, name, found, gave));
}

/// Whether a function of the library handles values whatever they are, so that one can be a
/// place. Others copy them.
pub(super) fn hands_on(full: &str) -> bool {
    let function = full
        .strip_prefix("std::option::")
        .or(full.strip_prefix("std::result::"));
    function.is_some_and(|f| !matches!(f, "unwrap_or_default" | "zip"))
}

impl<'s> Checker<'s> {
    /// The place `n` where a `&mut T` is called for, or a `&T` if it is not `mutable`. `inner`
    /// is that `T`, if it is known.
    pub(super) fn lent_on<'a>(
        &mut self,
        n: &'a Node,
        inner: Option<Ty>,
        mutable: bool,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let looked = self.peel(n, inner, cx)?;
        if n.kind == Kind::Ref && super::places::is_lent_part(&n.kids[0]) {
            let msg = "a part of a list can be lent to a function or have a name of its own, `let part = &mut list[a..b];`, but it cannot be kept in another value";
            self.error(cx, "E0403", n, msg.to_string(), None);
            return None;
        }
        let got = cx.resolve(looked.ty);
        if let Some(want) = inner.filter(|want| !cx.unify(*want, got)) {
            let as_place = |t: Ty| Ty::Ref(cx.resolve(t).leak(), mutable);
            let (want, got) = (as_place(want), as_place(got));
            let msg = format!("expected `{}`, found `{}`", want.name(), got.name());
            // `&mut self.guard` for the place behind a lock that is held.
            let behind = got.target().behind().map(|(inner, _)| cx.resolve(inner));
            let is_behind = n.kind == Kind::Ref && behind == Some(want.target());
            let fix = is_behind.then(|| {
                let star = Node::new(Kind::Unary, "*", vec![n.kids[0].clone()]);
                let better = Node::new(Kind::Ref, n.val.clone(), vec![star]);
                self.swap(cx, n, &better, "lend what is behind it".to_string())
            });
            self.error(cx, "E0201", n, msg, fix);
            return None;
        }
        // A lock changes in the hands of whoever looks at it.
        // The place of what no copy can stand for is given to whoever only looks at it.
        let is_place = got.is_fixed() || self.sigs.copier(got).is_some();
        let changes = mutable && !Self::is_in_lead(cx);
        if changes && !is_place && !self.writable(n, looked.spot.as_ref(), cx) {
            return None;
        }
        if let Some((var, path)) = looked.var_and_path() {
            if changes {
                self.may_write(var, path, "lent", n, cx);
                cx.note_write(var, path, None);
            }
            cx.lent.push((var, path.to_string(), mutable));
        }
        let ty = Ty::Ref(got.leak(), mutable);
        cx.note(n, ty);
        Some(ty)
    }

    /// Whether `value` has to lend its place on where a `want` is called for.
    pub(super) fn lends_on(value: &Node, want: Option<Ty>) -> Option<(Ty, bool)> {
        match want {
            Some(Ty::Ref(t, mutable)) if is_place(value) => Some((*t, mutable)),
            _ => None,
        }
    }

    /// Whether a value is a variable that stands for a place which can be changed, and what is
    /// there cannot be taken out of it. Its value is the place then.
    pub(super) fn passes_on(&self, n: &Node, cx: &mut Cx<'_>) -> bool {
        let var = cx.lookup(&n.val).filter(|_| n.kind == Kind::Var);
        let ty = var.and_then(|v| cx.vars[v].ty).map(|t| cx.resolve(t));
        let (Some(var), Some(ty)) = (var, ty.filter(|_| !self.sigs.runtime)) else {
            return false;
        };
        // An array is not copied either.
        let owned = self.sigs.is_owned(ty.target())
            || matches!(ty.target(), Ty::Arr(..))
            || cx.taken_over.contains(&(std::ptr::from_ref(n) as usize));
        if !owned && Self::is_to_change(var, cx) {
            cx.copied.insert(std::ptr::from_ref(n) as usize);
        }
        owned && matches!(ty, Ty::Ref(_, true))
    }

    /// Whether the variable stands for something that was lent to be changed, or for part of it.
    fn is_to_change(var: usize, cx: &Cx<'_>) -> bool {
        matches!(cx.vars[var].ty, Some(Ty::Ref(_, true)))
            || cx
                .origins
                .get(&var)
                .is_some_and(|from| from.iter().any(|v| Self::is_to_change(*v, cx)))
    }

    /// `place?` where the value cannot be taken out of its place: what is in there is looked at
    /// where it is. The type of that, if this is such a place.
    pub(super) fn looked_at_inside<'a>(&mut self, n: &'a Node, cx: &mut Cx<'a>) -> Option<Ty> {
        if !matches!(n.kind, Kind::Var | Kind::Field | Kind::Index) || self.sigs.runtime {
            return None;
        }
        let looked = self.look(n, None, cx)?;
        let ty = cx.resolve(looked.ty);
        let stays = looked
            .spot
            .as_ref()
            .is_some_and(|s| s.movable != Movable::Yes && s.writable != Writable::Constant);
        let Ty::Named("option", [inside]) = ty else {
            return None;
        };
        if !stays || inside.is_open() || !self.sigs.is_owned(*inside) {
            return None;
        }
        self.lent_on(n, Some(ty), false, cx)?;
        Some(Ty::Ref(inside, false))
    }

    /// `let (n, s) = match r { P { n, s } => (n, s) };`, which `let P { n, s } = r;` stands for:
    /// what the pattern found in something that is lent to be changed can be changed there under
    /// the same names.
    pub(super) fn taken_over(decl: &Node, cx: &mut Cx<'_>) {
        let init = &decl.kids[1];
        let Some(arm) = init.kids.get(1).filter(|_| init.kind == Kind::Match) else {
            return;
        };
        let value = match arm.kids.last().map(|body| body.kids.as_slice()) {
            Some([value]) => value,
            _ => return,
        };
        let found: Vec<&Node> = match value.kind {
            Kind::Var => vec![value],
            Kind::StructLit if crate::types::is_tuple(&value.val) => {
                value.kids.iter().filter_map(|k| k.kids.first()).collect()
            }
            _ => return,
        };
        let names = crate::names::all(&decl.val);
        if names.eq(found.iter().map(|n| n.val.as_str())) {
            let all = found.into_iter().chain([init]);
            cx.taken_over
                .extend(all.map(|n| std::ptr::from_ref(n) as usize));
        }
    }

    /// Whether the name in `n` is one of those for something that is only looked at, which it
    /// still is under the new name.
    pub(super) fn is_seen_on(&self, n: &Node, cx: &Cx<'_>) -> bool {
        let ty = cx.lookup(&n.val).and_then(|v| cx.vars[v].ty);
        let is_one = cx.taken_over.contains(&(std::ptr::from_ref(n) as usize));
        let owned = |t: &Ty| self.sigs.is_owned(cx.resolve(*t));
        is_one && n.kind == Kind::Var && matches!(ty, Some(Ty::Ref(t, false)) if owned(t))
    }

    /// What the value was only looked at by that such names were taken from.
    pub(super) fn seen_in<'a>(decl: &Node, cx: &Cx<'a>) -> Option<&'a Node> {
        let init = &decl.kids[1];
        let is_one = cx.taken_over.contains(&(std::ptr::from_ref(init) as usize));
        let of = init
            .kids
            .first()
            .filter(|k| is_one && k.kind == Kind::Var)?;
        cx.vars[cx.lookup(&of.val)?].lender
    }

    /// Whether a `match` gives such names to what is in something that is lent to be changed.
    pub(super) fn is_taken_over(n: &Node, looked: &Looked, cx: &Cx<'_>) -> bool {
        let of = looked.var().and_then(|v| cx.vars[v].ty);
        matches!(of, Some(Ty::Ref(_, true)))
            && cx.taken_over.contains(&(std::ptr::from_ref(n) as usize))
    }

    /// The name of the variable whose place was copied for the value of a `let`.
    pub(super) fn copied_place<'n>(decl: &'n Node, cx: &Cx<'_>) -> Option<&'n str> {
        fn find<'n>(n: &'n Node, copied: &std::collections::HashSet<usize>) -> Option<&'n str> {
            let is_it = copied.contains(&(std::ptr::from_ref(n) as usize));
            match is_it {
                true => Some(&n.val),
                false => n.kids.iter().find_map(|k| find(k, copied)),
            }
        }
        find(decl.kids.get(1)?, &cx.copied)
    }

    /// What a call that gives a place was found to be: the place itself.
    pub(super) fn as_place(inner: Ty, mutable: bool, since: usize, cx: &Cx<'_>) -> Looked {
        let (var, path) = match cx.lent[since..].first() {
            Some((var, path, _)) => (Some(*var), path.clone()),
            None => (None, String::new()),
        };
        let spot = Spot {
            var,
            path,
            writable: match mutable {
                true => Writable::Yes,
                false => Writable::Shared,
            },
            movable: Movable::Borrowed,
        };
        Looked {
            ty: inner,
            spot: Some(spot),
        }
    }

    /// Notes that a call which returns a `ret` can return a place in what was lent to it.
    pub(super) fn note_lent(ret: Ty, cx: &mut Cx<'_>) {
        let lent = std::mem::take(&mut cx.lent_to_call);
        if has_place(cx.resolve(ret)) {
            cx.lent.extend(lent);
        }
    }

    /// The variables from `first` on were made of the places lent since `since`, which are
    /// not free as long as one of the names is used. The names are known below the node at
    /// `depth` of the current path, from its child `from` on.
    pub(super) fn hold_lent<'a>(
        since: usize,
        first: usize,
        by: &str,
        (depth, from): (usize, usize),
        cx: &mut Cx<'a>,
    ) {
        let lenders: Vec<(usize, String, bool)> = cx.lent[since..].to_vec();
        let vars = first..cx.vars.len();
        let names: Vec<&'a str> = cx.vars[vars.clone()].iter().map(|v| v.name).collect();
        for var in vars {
            let from = lenders.iter().map(|(v, ..)| *v).collect();
            cx.origins.insert(var, from);
        }
        for (i, (var, path, mutable)) in lenders.iter().enumerate() {
            if lenders[..i].contains(&lenders[i]) {
                continue;
            }
            cx.held.push(Held {
                var: *var,
                path: path.clone(),
                mutable: *mutable,
                by: by.to_string(),
                taker: None,
                names: Some(names.clone()),
                depth,
                since: from,
                cursor: None,
                is_part: false,
            });
        }
    }

    /// Whether a place in the variable is still there when the function is over: it belongs
    /// to the caller.
    fn outlives(var: usize, cx: &Cx<'_>) -> bool {
        let is_param = (cx.outside..cx.outside + cx.params).contains(&var);
        if is_param {
            return cx.vars[var]
                .ty
                .is_some_and(|t| has_place(t) || matches!(t, Ty::Slice(..)));
        }
        match cx.origins.get(&var) {
            Some(from) => {
                !from.is_empty()
                    && from
                        .iter()
                        .all(|v| *v < cx.outside || Self::outlives(*v, cx))
            }
            None => false,
        }
    }

    /// Reports a place among those lent since `since` that is gone when the function returns.
    pub(super) fn outlive_the_call(&mut self, n: &Node, since: usize, cx: &Cx<'_>) {
        let gone = cx.lent[since..]
            .iter()
            .find(|(var, ..)| *var >= cx.outside && !Self::outlives(*var, cx));
        if let Some((var, ..)) = gone {
            let msg = format!(
                "`{}` belongs to this function and is gone when it returns, so no place in it can be returned; only one in a parameter that is a `&mut` can",
                cx.vars[*var].name
            );
            self.error(cx, "E0401", n, msg, None);
        }
    }

    /// The variables of the function that the places are in which the variable declared by `s`
    /// comes to stand for later. Those that are not known yet have to be made of these.
    pub(super) fn moves_to(&self, s: &Node, cx: &Cx<'_>) -> Vec<usize> {
        let Some(body) = cx.f.kids.get(3) else {
            return Vec::new();
        };
        let mut names = Vec::new();
        assigned_to(body, &s.val, &mut names);
        // A name that is not known yet stands for something in what it is made of.
        let (mut into, mut at) = (Vec::new(), 0);
        let (mut gave, mut given) = (Vec::new(), 0);
        loop {
            if let Some(name) = names.get(at).copied() {
                at += 1;
                match cx.lookup(name) {
                    // Another place in what it stands for already.
                    _ if name == s.val => {}
                    Some(var) => {
                        into.push(var);
                        if cx.cursors.contains(&var) {
                            assigned_to(body, name, &mut names);
                        }
                    }
                    None => {
                        made_of(body, name, &mut names, &mut gave);
                        assigned_to(body, name, &mut names);
                    }
                }
            } else if let Some(name) = gave.get(given).copied() {
                // It is free again, and what it stood for or will stand for is not.
                given += 1;
                assigned_to(body, name, &mut names);
                match cx.lookup(name).and_then(|var| cx.origins.get(&var)) {
                    Some(from) => into.extend(from),
                    None => made_of(body, name, &mut names, &mut gave),
                }
            } else {
                break;
            }
        }
        let mut all = Vec::new();
        while let Some(var) = into.pop() {
            if !all.contains(&var) {
                all.push(var);
                into.extend(cx.origins.get(&var).into_iter().flatten());
            }
        }
        all
    }

    /// `&list`, `&list[1..]` or the same for a text as what such a variable stands for. Gives the
    /// type of what is there, and notes what that is in as lent.
    pub(super) fn part<'a>(
        &mut self,
        x: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        if matches!(x.kind, Kind::If | Kind::Match) {
            return self.part_by_ways(x, want, cx);
        }
        if x.kind != Kind::Ref {
            let msg = "this variable comes to stand for parts of a list; give it a list that has a name or a part of one, `&list[a..b]`";
            self.error(cx, "E0403", x, msg.to_string(), None);
            return None;
        }
        let looked = self.peel(x, None, cx)?;
        let ty = cx.resolve(looked.ty).target();
        let got = match ty.element() {
            Some(e) => Ty::Vec(e.leak()),
            None => ty,
        };
        if want.is_some_and(|want| !cx.unify(want, got)) {
            let want = want.map_or(String::new(), Ty::name);
            let msg = format!("expected `&{want}`, found `&{}`", got.name());
            self.error(cx, "E0201", x, msg, None);
            return None;
        }
        let place = match super::places::is_part(&x.kids[0]) {
            true => self.child(x, 0, cx, |c, part, cx| {
                c.child(part, 0, cx, |c, of, cx| c.look(of, None, cx))
            }),
            false => Some(looked),
        };
        if let Some((var, path)) = place.as_ref().and_then(Looked::var_and_path) {
            let lent = (var, path.to_string(), false);
            match cx.part_cursors.contains(&var) {
                // A part of a part is one of the list as well.
                true => {
                    let of = cx
                        .held
                        .iter()
                        .filter(|h| matches!(&h.cursor, Some((cursor, _)) if *cursor == var));
                    let mut all: Vec<(usize, String, bool)> = Vec::new();
                    for h in of {
                        all.push((h.var, h.path.clone(), false));
                        let also = h.cursor.iter().flat_map(|(_, also)| also);
                        all.extend(also.map(|v| (*v, String::new(), false)));
                    }
                    cx.lent.extend(all);
                }
                false => cx.lent.push(lent),
            }
        }
        Some(got)
    }

    /// The same for `if left { &list[..m] } else { &list[m..] }`, where each way has its own.
    fn part_by_ways<'a>(&mut self, x: &'a Node, want: Option<Ty>, cx: &mut Cx<'a>) -> Option<Ty> {
        let mut ends = Vec::new();
        crate::ast::ends_of(x, &mut ends);
        cx.parts
            .extend(ends.into_iter().map(|end| std::ptr::from_ref(end) as usize));
        let place = Ty::Ref(want.unwrap_or_else(|| cx.fresh()).leak(), false);
        let got = match x.kind {
            Kind::If => self.if_value(x, Some(place), cx),
            _ => self.match_value(x, Some(place), cx),
        }?;
        note_part(x);
        cx.note(x, got);
        Some(cx.resolve(got).target())
    }

    /// The end of one of these ways.
    pub(super) fn part_at_end<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let want = want.map(|t| cx.resolve(t).target());
        let got = self.part(n, want.filter(|t| !matches!(t, Ty::Infer(_))), cx)?;
        let ty = Ty::Ref(got.leak(), false);
        n.target.set(Ty::named(OF_PARTS));
        cx.note(n, ty);
        Some(ty)
    }

    /// `at = &node.next;`: from here on the variable stands for that place.
    pub(super) fn point_elsewhere<'a>(&mut self, s: &'a Node, var: usize, cx: &mut Cx<'a>) {
        let (inner, mutable) = match cx.vars[var].ty.map(|t| cx.resolve(t)) {
            Some(Ty::Ref(inner, mutable)) => (*inner, mutable),
            _ => return,
        };
        cx.note(s, Ty::Ref(inner.leak(), mutable));
        let is_of_parts = cx.part_cursors.contains(&var);
        if is_of_parts && cx.is_part_in_use(var) {
            let msg = format!(
                "`{0}` cannot be given another part here: something found in the one it has is still used; copy that with `clone`, or keep its position",
                s.val
            );
            self.error(cx, "E0404", s, msg, None);
            return;
        }
        if is_of_parts {
            cx.note_change(var, "");
        }
        let since = cx.lent.len();
        let place = Ty::Ref(inner.leak(), mutable);
        // What it stood for so far is free again.
        let of_it = |h: &Held<'_>| matches!(&h.cursor, Some((of, _)) if *of == var);
        let own = cx.held.iter().position(of_it);
        let names = own.and_then(|i| cx.held[i].names.replace(Vec::new()));
        let got = self.child(s, 0, cx, |c, v, cx| match is_of_parts {
            true => c.part(v, Some(inner), cx),
            false => c.expect(v, place, "place", cx),
        });
        if let Some(i) = own {
            cx.held[i].names = names;
        }
        if got.is_none() {
            return;
        }
        self.stays_within(s, var, since, cx);
        cx.note_come_to(var, since);
    }

    /// Reports a place among those lent since `since` that the variable cannot come to stand
    /// for, because nothing watches over it as long as the variable is used.
    pub(super) fn stays_within(&mut self, s: &Node, var: usize, since: usize, cx: &Cx<'_>) {
        let known = cx.held.iter().find_map(|h| match &h.cursor {
            Some((of, also)) if *of == var => Some((h.var, also.clone())),
            _ => None,
        });
        let is_known = |v: usize| {
            v == var
                || known
                    .as_ref()
                    .is_some_and(|(first, also)| *first == v || also.contains(&v))
        };
        let mut from = cx.lent[since..].iter().map(|(v, ..)| *v);
        let fits =
            var >= cx.outside && from.all(|v| Self::stems_from(v, &is_known, &mut vec![], cx));
        if !fits {
            let msg = format!(
                "`{0}` can only come to stand for places in what it started with, or in a variable from before the `let` of `{0}`",
                s.val
            );
            self.error(cx, "E0403", s, msg, None);
        }
    }

    /// Whether the variable is one of these, or was made of them and comes to nothing else.
    /// `seen` are those that are being looked at.
    fn stems_from(
        var: usize,
        is_known: &dyn Fn(usize) -> bool,
        seen: &mut Vec<usize>,
        cx: &Cx<'_>,
    ) -> bool {
        if is_known(var) || seen.contains(&var) {
            return true;
        }
        let Some(from) = cx.origins.get(&var).filter(|from| !from.is_empty()) else {
            return false;
        };
        seen.push(var);
        let also = cx.held.iter().filter_map(|h| match &h.cursor {
            Some((of, also)) if *of == var => Some(also),
            _ => None,
        });
        from.iter()
            .chain(also.flatten())
            .all(|v| Self::stems_from(*v, is_known, seen, cx))
    }

    /// Reports `std::mem::swap(&mut a, &mut b)` for a `mut a` that is a `&mut` itself and was
    /// found in a pattern: Rust would give the variable another target there, and here what is
    /// in the place would change.
    pub(super) fn not_the_reference(&mut self, n: &Node, cx: &Cx<'_>) {
        for a in &n.kids {
            let var = Some(a).filter(|a| a.kind == Kind::Ref && a.val == "&mut");
            let var = var.and_then(|a| {
                cx.lookup(&a.kids[0].val)
                    .filter(|_| a.kids[0].kind == Kind::Var)
            });
            let Some(var) = var.map(|v| &cx.vars[v]) else {
                continue;
            };
            let is_param = cx.f.kids[0].kids.iter().any(|p| p.val == var.name);
            if var.mutable && !is_param && matches!(var.ty, Some(Ty::Ref(_, true))) {
                let msg = format!(
                    "`{0}` stands for a place, and this would change what is there; write `{0}` without `&mut` if that is meant, or give `{0}` another place with `{0} = &mut place;`",
                    var.name
                );
                self.error(cx, "E0403", a, msg, None);
            }
        }
    }

    /// Whether a type argument can be a place in a call of this function.
    pub(super) fn takes_places(&self, full: &str, ty: Ty) -> bool {
        let _: &'s Signatures = self.sigs;
        let of_entry = || full.rsplit_once("::").is_some_and(|(of, _)| is_entry(of));
        let hands_it_on = || hands_on(full) || of_entry() || self.goes_through_places(full, ty);
        matches!(ty, Ty::Ref(_, true)) && hands_it_on()
    }
}
