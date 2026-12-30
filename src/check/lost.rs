//! What a program changes in a `Cell`, in a `RefCell` or behind a lock that lies in an element
//! of a list, where the element is a copy. Rust lends the elements of `list.iter().rev()` or
//! `list.first()`, so what is changed in them stays. Functions of the library hand on copies here,
//! which nobody notices unless something in them changes although they were only lent.

use std::collections::HashSet;

use crate::ast::{Kind, Node};
use crate::defs::{last_part, FnSig, LIBRARY};
use crate::names;
use crate::types::Ty;

use super::context::Cx;
use super::unseen::has_shared;
use super::Checker;

/// The names in reach, each with what made the copy that it stands for, if it is one.
type Names<'n> = Vec<(&'n str, Option<&'n str>)>;

/// The functions that change something in what is only lent to them, found in the notes of the
/// tree.
struct Walk<'c, 's> {
    checker: &'c Checker<'s>,
    /// Looks for functions that ask how many owners something has instead: a copy is one more.
    counts: bool,
}

/// Something that is changed in a copy: the call, what is copied and by which function.
type Lost<'n> = (&'n Node, Ty, &'n str);

impl<'n> Walk<'_, '_> {
    /// Whether a value of this type has something in itself that changes although the value is
    /// only lent. What it shares with others, in an `Rc`, is not in a copy of it. Where the type
    /// is not known here, it can be any that has the function `changing`.
    fn has_cell(&self, ty: Ty, changing: Option<&str>) -> bool {
        let sigs = self.checker.sigs;
        if self.counts {
            return has_shared(sigs, ty);
        }
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            match t {
                Ty::Named("arc" | "weak" | "sender", _) => {}
                t if t.is_fixed() => return true,
                Ty::Named(name, args) => {
                    pending.extend_from_slice(args);
                    if let Some(def) = sigs.type_def(name).filter(|_| seen.insert(name)) {
                        let slots = def.members.iter().flat_map(|m| &m.slots);
                        // What `T` stands for here is among the arguments.
                        pending.extend(slots.map(|s| s.ty.subst(&def.generics, args)));
                    }
                }
                Ty::Dyn(..) | Ty::Param(_) => {
                    let Some(function) = changing else {
                        return true;
                    };
                    let functions = sigs.with_name(function);
                    let owners = functions
                        .iter()
                        .filter_map(|f| sigs.function(f)?.params.first());
                    pending.extend(
                        owners
                            .map(|t| t.target())
                            .filter(|t| matches!(t, Ty::Named(..))),
                    );
                }
                Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => pending.push(*t),
                _ => {}
            }
        }
        false
    }

    /// The function that made a copy which this expression is, or is a part of.
    fn copied(&self, n: &'n Node, names: &Names<'n>) -> Option<&'n str> {
        // What lies in an `Rc` is shared by all of its copies.
        if matches!(n.ty.behind(), Some((Ty::Named("arc", _), _))) {
            return None;
        }
        // A variable for parts of a list looks at the list.
        if self.counts && is_looked_at(n) {
            return None;
        }
        let first = || self.copied(n.kids.first()?, names);
        match n.kind {
            Kind::Var => {
                let root = n.val.split('.').next()?;
                names.iter().rev().find(|(name, _)| *name == root)?.1
            }
            // `list[1..]`
            Kind::Index if n.kids[1].kind == Kind::Range => first().or(Some("[..]")),
            Kind::Field | Kind::Index | Kind::Ref | Kind::Unary | Kind::Try | Kind::As => first(),
            Kind::If | Kind::Match | Kind::Arm | Kind::Block => {
                let from = usize::from(matches!(n.kind, Kind::If | Kind::Match));
                let last = |k: &'n Node| match k.kind {
                    Kind::Block => self.copied(k.kids.last()?, names),
                    Kind::Arm | Kind::If | Kind::Match => self.copied(k, names),
                    _ => None,
                };
                n.kids[from..].iter().find_map(last)
            }
            Kind::Call => {
                let by = self.copied_by_call(n, names)?;
                n.ty.get()
                    .is_some_and(|t| self.has_cell(t, None))
                    .then_some(by)
            }
            _ => None,
        }
    }

    fn copied_by_call(&self, n: &'n Node, names: &Names<'n>) -> Option<&'n str> {
        let Some(Ty::Named(full, _)) = n.target.get() else {
            return None;
        };
        let given = || n.kids.iter().find_map(|k| self.copied(k, names));
        let gives_place = matches!(n.ty.get(), Some(Ty::Ref(..)));
        if !full.starts_with(LIBRARY) {
            return match gives_place {
                true => given(),
                false => self.hands_on(full).then(|| last_part(full)),
            };
        }
        let of = n.kids.first()?;
        if self.counts && gives_owners(full) {
            return None;
        }
        let sig = self.checker.sigs.function(full)?;
        // `list.iter().map(|x| ..)` gives what the lambda does.
        let made = n.kids.last().filter(|_| self.counts && is_made_by(full));
        if let Some(lambda) = made.filter(|k| k.kind == Kind::Lambda) {
            let mut names = names.clone();
            self.bind_lambda(n, lambda, (full, sig), &mut names);
            return self.copied(lambda.kids.last()?.kids.last()?, &names);
        }
        if let Some(by) = self.copied(of, names) {
            return Some(by);
        }
        // What a lock keeps from others and what is in a `RefCell` is lent.
        let is_held = |t: Ty| matches!(t.handle(), Some(name) if name != "arc");
        if self.counts && (n.ty.behind().is_some() || sig.ret.any(&mut |t| is_held(t))) {
            return None;
        }
        let is_lent = matches!(
            sig.params.first(),
            Some(Ty::Ref(_, false) | Ty::Slice(_, false))
        );
        // `option.as_ref()` leaves the value where it is.
        let gives_place = gives_place || sig.ret.any(&mut |t| matches!(t, Ty::Ref(..)));
        let is_kept = is_lent && !gives_place && lies_somewhere(of);
        is_kept.then(|| last_part(full))
    }

    /// Whether a function of the program returns a copy of something that is only lent to it, or
    /// of a part of that, where Rust returns a reference: `self.items.iter().find(..)`.
    fn hands_on(&self, full: &str) -> bool {
        let items = self.checker.program.items;
        let (Some(f), Some(sig)) = (
            items.iter().find(|f| f.kind == Kind::Fn && f.val == full),
            self.checker.sigs.function(full),
        ) else {
            return false;
        };
        let is_lent = |t: &Ty| matches!(t, Ty::Ref(..) | Ty::Slice(..));
        let params = f.kids[0].kids.iter().zip(&sig.params);
        let lent: Vec<&str> = params
            .filter(|(_, t)| is_lent(t))
            .map(|(p, _)| p.val.as_str())
            .collect();
        !lent.is_empty() && self.returns_part(&f.kids[3], &f.kids[3], &lent)
    }

    fn returns_part(&self, n: &Node, body: &Node, lent: &[&str]) -> bool {
        match n.kind {
            Kind::Lambda => false,
            Kind::Return => n
                .kids
                .first()
                .is_some_and(|e| self.is_part(e, body, lent, MAX_STEPS)),
            _ => n.kids.iter().any(|k| self.returns_part(k, body, lent)),
        }
    }

    /// Whether an expression in the body of another function, which may have no notes yet, is
    /// a copy of a part of one of its parameters `lent`.
    fn is_part(&self, n: &Node, body: &Node, lent: &[&str], steps: usize) -> bool {
        let Some(steps) = steps.checked_sub(1) else {
            return false;
        };
        let of = |k: &Node| self.is_part(k, body, lent, steps);
        match n.kind {
            Kind::Var => {
                let root = n.val.split('.').next().unwrap_or(&n.val);
                lent.contains(&root) || made_from(body, root).is_some_and(of)
            }
            Kind::Call => {
                let name = last_part(&n.val).trim_start_matches('.');
                let is_wrap = matches!(&*n.val, "some" | "ok");
                let is_own = || self.can_be_own(n, name);
                (is_wrap || n.val.starts_with('.') && !is_own()) && n.kids.first().is_some_and(of)
            }
            Kind::Field | Kind::Index | Kind::Ref | Kind::Unary | Kind::Try => of(&n.kids[0]),
            Kind::Block => n.kids.last().is_some_and(of),
            Kind::Arm => n.kids.last().is_some_and(of),
            Kind::If | Kind::Match => n.kids[1..].iter().any(of),
            _ => false,
        }
    }

    /// Whether a call of a function called `name` can mean one of the program, as far as the
    /// call itself tells.
    fn can_be_own(&self, n: &Node, name: &str) -> bool {
        let sigs = self.checker.sigs;
        sigs.with_name(name).iter().any(|full| {
            let Some(sig) = sigs.function(full) else {
                return false;
            };
            let fits = |(k, p): (&Node, &Ty)| k.kind != Kind::Lambda || matches!(p, Ty::Fn(..));
            sig.params.len() == n.kids.len() && n.kids.iter().zip(&sig.params).all(fits)
        })
    }

    /// The first change of something in a copy.
    fn lost(&self, n: &'n Node, names: &mut Names<'n>) -> Option<Lost<'n>> {
        let scope = names.len();
        let found = self.lost_in(n, names);
        // A `let` is there for the statements after it.
        if !matches!(
            n.kind,
            Kind::Let
                | Kind::LetMut
                | Kind::LetTuple
                | Kind::Assign
                | Kind::Bind
                | Kind::Pattern
                | Kind::OneOf
        ) {
            names.truncate(scope);
        }
        found
    }

    fn lost_in(&self, n: &'n Node, names: &mut Names<'n>) -> Option<Lost<'n>> {
        match n.kind {
            Kind::Let | Kind::LetMut | Kind::LetTuple => {
                let init = n.kids.get(1)?;
                let found = self.lost(init, names);
                let by = self.copied(init, names).filter(|_| !self.is_owner(n, init));
                names.extend(names::all(&n.val).map(|name| (name, by)));
                found
            }
            Kind::Assign => {
                let found = self.lost(&n.kids[0], names);
                let by = self.copied(&n.kids[0], names);
                if let Some(by) = by.filter(|_| !self.is_owner(n, &n.kids[0])) {
                    names.push((&n.val, Some(by)));
                }
                found
            }
            Kind::ForEach => {
                let by = self.copied(&n.kids[0], names);
                let found = self.lost(&n.kids[0], names);
                names.extend(names::all(&n.val).map(|name| (name, by)));
                found.or_else(|| self.lost(&n.kids[1], names))
            }
            Kind::Match => {
                let by = self.copied(&n.kids[0], names);
                self.lost(&n.kids[0], names).or_else(|| {
                    n.kids[1..].iter().find_map(|arm| {
                        let scope = names.len();
                        bound(arm, by, names);
                        let found = arm.kids.iter().find_map(|k| self.lost(k, names));
                        names.truncate(scope);
                        found
                    })
                })
            }
            Kind::Call => self
                .changed_by(n, names)
                .or_else(|| self.in_arguments(n, names)),
            _ => n.kids.iter().find_map(|k| self.lost(k, names)),
        }
    }

    /// Whether the variable of a statement can well have a value of its own in Rust, where owners
    /// are counted: the values of a list that was made can be copies there too, which `cloned()`
    /// says and nothing here.
    fn is_owner(&self, s: &Node, value: &Node) -> bool {
        let is_list = |t: Ty| t.element().is_some() || t.items().is_some();
        // `&list[1..]` is a look at it, whoever has the values.
        let is_part = matches!(value.kind, Kind::Ref | Kind::Index);
        let is_made = !is_part && value.ty.get().is_some_and(is_list);
        // `rest = &rest[1..];` for a variable that stands for parts of a list.
        let moves_on = s.kind == Kind::Assign && matches!(s.ty.get(), Some(Ty::Ref(..)));
        self.counts && (is_looked_at(s) || is_made || moves_on)
    }

    /// The call itself, if it changes something in a copy that it gets.
    fn changed_by(&self, n: &'n Node, names: &Names<'n>) -> Option<Lost<'n>> {
        let Some(Ty::Named(full, _)) = n.target.get() else {
            return None;
        };
        let params = &self.checker.sigs.function(full)?.params;
        let is_meant = match self.counts {
            true => self.checker.asks_owners(full, params),
            false => self.checker.changes_unseen(full, params),
        };
        if !is_meant {
            return None;
        }
        let function = last_part(full);
        n.kids.iter().zip(params).find_map(|(k, param)| {
            let ty = k.ty.get()?;
            let is_lent = matches!(param, Ty::Ref(..) | Ty::Slice(..));
            let by = self.copied(k, names)?;
            (is_lent && self.has_cell(ty, Some(function))).then_some((n, ty.target(), by))
        })
    }

    /// Adds what the parameters of a `lambda` stand for that the call `n` hands to the function
    /// `full` of the library.
    fn bind_lambda(
        &self,
        n: &'n Node,
        lambda: &'n Node,
        (full, sig): (&'n str, &FnSig),
        names: &mut Names<'n>,
    ) {
        let by = n.kids.first().and_then(|of| self.copied(of, names));
        let at = n.kids.iter().position(|k| std::ptr::eq(k, lambda));
        let params = match at.and_then(|at| sig.params.get(at)) {
            Some(Ty::Fn(params, _)) => *params,
            _ => &[],
        };
        // `option.as_ref()` leaves the value where it is, so the lambda gets that.
        let is_lent = |of: &Node| {
            let sig = match of.target.get().filter(|_| self.counts) {
                Some(Ty::Named(full, _)) => self.checker.sigs.function(full),
                _ => None,
            };
            sig.is_some_and(|s| s.ret.any(&mut |t| matches!(t, Ty::Ref(..))))
        };
        let of = (n.kids.first()).filter(|of| lies_somewhere(of) && !is_lent(of));
        let binds = lambda.kids.iter().take(lambda.kids.len().saturating_sub(1));
        for (j, bind) in binds.enumerate() {
            // What is no reference was copied out of the list for the lambda.
            let is_value = !matches!(params.get(j), Some(Ty::Ref(..)) | None);
            let by = by.or(of.filter(|_| is_value).map(|_| last_part(full)));
            names.extend(names::all(&bind.val).map(|name| (name, by)));
        }
    }

    /// The same in the arguments of a call: what a lambda gets may be a copy.
    fn in_arguments(&self, n: &'n Node, names: &mut Names<'n>) -> Option<Lost<'n>> {
        let sig = match n.target.get() {
            Some(Ty::Named(full, _)) if full.starts_with(LIBRARY) => {
                self.checker.sigs.function(full).map(|s| (full, s))
            }
            _ => None,
        };
        for (i, k) in n.kids.iter().enumerate() {
            let scope = names.len();
            if let (Kind::Lambda, Some(called)) = (k.kind, sig) {
                self.bind_lambda(n, &n.kids[i], called, names);
            }
            let found = self.lost(k, names);
            names.truncate(scope);
            if found.is_some() {
                return found;
            }
        }
        None
    }
}

/// Whether what a function of the library makes has owners of its own in Rust as well.
fn gives_owners(full: &str) -> bool {
    let makes = ["cloned", "copied", "to_vec", "to_owned", "upgrade"];
    makes.contains(&last_part(full))
}

/// Whether a function of the library gives what the lambda makes that it gets last.
fn is_made_by(full: &str) -> bool {
    let makes = [
        "map",
        "filter_map",
        "flat_map",
        "map_while",
        "and_then",
        "fold",
        "map_or",
        "map_or_else",
    ];
    makes.contains(&last_part(full))
}

/// Whether a part of a list, or a variable that gets one, is noted to look at the list.
fn is_looked_at(n: &Node) -> bool {
    matches!(
        n.target.get(),
        Some(Ty::Named(super::lending::OF_PARTS | super::places::PART, _))
    )
}

/// How many expressions are followed to find out what a function returns.
const MAX_STEPS: usize = 24;

/// What a variable of a function was made from, by the first place that declares its name.
fn made_from<'n>(n: &'n Node, name: &str) -> Option<&'n Node> {
    let declares = |n: &Node| names::all(&n.val).any(|v| v == name);
    fn binds(n: &Node, name: &str) -> bool {
        let is_it = n.kind == Kind::Bind && names::all(&n.val).any(|v| v == name);
        let is_pattern = matches!(n.kind, Kind::Bind | Kind::Pattern | Kind::OneOf | Kind::Arm);
        is_it || is_pattern && n.kids.iter().any(|k| binds(k, name))
    }
    match n.kind {
        Kind::Let | Kind::LetMut | Kind::LetTuple if declares(n) => n.kids.get(1),
        Kind::ForEach if declares(n) => n.kids.first(),
        Kind::Match if n.kids[1..].iter().any(|arm| binds(arm, name)) => n.kids.first(),
        _ => n.kids.iter().find_map(|k| made_from(k, name)),
    }
}

/// Whether a value stays where it is when somebody looks at it: it is no value made on the spot.
fn lies_somewhere(n: &Node) -> bool {
    match n.kind {
        Kind::Var | Kind::Field | Kind::Index => true,
        Kind::Ref | Kind::Unary => n.kids.first().is_some_and(lies_somewhere),
        Kind::Call => {
            n.ty.behind().is_some() || matches!(n.ty.get(), Some(Ty::Ref(..) | Ty::Slice(..)))
        }
        _ => false,
    }
}

/// Adds the names that a pattern binds.
fn bound<'n>(n: &'n Node, by: Option<&'n str>, names: &mut Names<'n>) {
    for k in &n.kids {
        match k.kind {
            Kind::Bind => {
                names.extend(names::all(&k.val).map(|name| (name, by)));
                bound(k, by, names);
            }
            Kind::Pattern | Kind::OneOf => bound(k, by, names),
            _ => {}
        }
    }
}

/// What made a copy, in words.
fn made_by(by: &str) -> String {
    match by {
        "[..]" => "a part of a list".to_string(),
        by => format!("what `{by}` gives"),
    }
}

impl Checker<'_> {
    /// Reports what is changed in a copy of something that Rust lends.
    pub(super) fn changes_in_copies(&mut self, f: &Node, cx: &Cx<'_>) {
        if self.sigs.runtime {
            return;
        }
        let walk = Walk {
            checker: self,
            counts: false,
        };
        let lost = walk.lost(&f.kids[3], &mut Vec::new());
        let Some((n, ty, by)) = lost else {
            return;
        };
        let function = last_part(match n.target.get() {
            Some(Ty::Named(full, _)) => full,
            _ => &n.val,
        });
        let how = made_by(by);
        let msg = format!(
            "`{function}` changes something in a `{}` that is only lent, and here it is a copy, as {how} is, so the change would be lost; keep the values in an `Rc`, as in `Vec<Rc<..>>`, or go over the list itself, `for x in &list`, or by an index, `list[i]`",
            ty.name()
        );
        let path = cx.path_of(n).unwrap_or_default();
        self.emit("E0408", msg, n.span, path, None);
    }

    /// Reports where a program asks how many owners a value has that is a copy here and lent in
    /// Rust: the copy is one more.
    pub(super) fn owners_of_copies(&mut self, f: &Node, cx: &Cx<'_>) {
        if self.sigs.runtime {
            return;
        }
        let walk = Walk {
            checker: self,
            counts: true,
        };
        let Some((n, _, by)) = walk.lost(&f.kids[3], &mut Vec::new()) else {
            return;
        };
        let msg = format!(
            "this asks how many owners a value has, and here it is a copy, as {} is, which is one owner more than in Rust; go over the list itself, `for x in &list`, or take the value by its index, `&list[i]`",
            made_by(by)
        );
        let path = cx.path_of(n).unwrap_or_default();
        self.emit("E0408", msg, n.span, path, None);
    }
}
