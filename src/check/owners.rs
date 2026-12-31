//! Where a program asks how many owners a value in an `Rc` has, and the value is a copy here that Rust
//! lends: `Rc::strong_count(v.first().unwrap())`. The copy is one owner more.

use crate::ast::{Kind, Node};
use crate::defs::{last_part, FnSig, LIBRARY};
use crate::names;
use crate::types::Ty;

use super::context::Cx;
use super::unseen::has_shared;
use super::Checker;

/// The names in reach, each with what made the copy that it stands for, if it is one.
type Names<'n> = Vec<(&'n str, Option<&'n str>)>;

/// A question for the owners of a copy: the call, and the function that made the copy.
type Asked<'n> = (&'n Node, &'n str);

/// Looks for such questions in the notes of the tree.
struct Walk<'c, 's> {
    checker: &'c Checker<'s>,
}

impl<'n> Walk<'_, '_> {
    /// The function that made a copy which this expression is, or is a part of.
    fn copied(&self, n: &'n Node, names: &Names<'n>) -> Option<&'n str> {
        // What lies in an `Rc` is shared by all of its copies.
        if matches!(n.ty.behind(), Some((Ty::Named("arc", _), _))) {
            return None;
        }
        // A variable for parts of a list looks at the list.
        if is_looked_at(n) {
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
                    .is_some_and(|t| has_shared(self.checker.sigs, t))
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
                false => {
                    let lent = self.checker.program.lent(self.checker.sigs);
                    let is_copy = lent.hands_on(last_part(full)) && !self.gives_clone(full);
                    is_copy.then(|| last_part(full))
                }
            };
        }
        let of = n.kids.first()?;
        if gives_owners(full) {
            return None;
        }
        let sig = self.checker.sigs.function(full)?;
        // `list.iter().map(|x| ..)` gives what the lambda does.
        let made = n.kids.last().filter(|_| is_made_by(full));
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
        if n.ty.behind().is_some() || sig.ret.any(&mut |t| is_held(t)) {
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

    /// Whether a function of the program makes another owner of what it returns, as with
    /// `Some(shape.clone())`, in every place where it gives something.
    fn gives_clone(&self, full: &str) -> bool {
        fn is_one(n: &Node) -> bool {
            match n.kind {
                Kind::Call if last_part(&n.val).trim_start_matches('.') == "clone" => true,
                Kind::Call if matches!(&*n.val, "some" | "ok") => {
                    n.kids.first().is_some_and(is_one)
                }
                Kind::Var => n.val == "none",
                Kind::Block | Kind::Arm => n.kids.last().is_some_and(is_one),
                Kind::If | Kind::Match => n.kids[1..].iter().all(is_one),
                Kind::Return => n.kids.first().is_none_or(is_one),
                _ => false,
            }
        }
        fn returns(n: &Node) -> bool {
            let is_right = n.kind != Kind::Return || is_one(n);
            is_right && (n.kind == Kind::Lambda || n.kids.iter().all(returns))
        }
        let items = self.checker.program.items.iter();
        let mut own = items.filter(|f| f.kind == Kind::Fn && f.val == full);
        own.next()
            .and_then(|f| f.kids.get(3))
            .is_some_and(|body| is_one(body) && returns(body))
    }

    /// The first question for the owners of a copy.
    fn asked(&self, n: &'n Node, names: &mut Names<'n>) -> Option<Asked<'n>> {
        let scope = names.len();
        let found = self.asked_in(n, names);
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

    fn asked_in(&self, n: &'n Node, names: &mut Names<'n>) -> Option<Asked<'n>> {
        match n.kind {
            Kind::Let | Kind::LetMut | Kind::LetTuple => {
                let init = n.kids.get(1)?;
                let found = self.asked(init, names);
                let by = self.copied(init, names).filter(|_| !self.is_owner(n, init));
                names.extend(names::all(&n.val).map(|name| (name, by)));
                found
            }
            Kind::Assign => {
                let found = self.asked(&n.kids[0], names);
                let by = self.copied(&n.kids[0], names);
                if let Some(by) = by.filter(|_| !self.is_owner(n, &n.kids[0])) {
                    names.push((&n.val, Some(by)));
                }
                found
            }
            Kind::ForEach => {
                let by = self.copied(&n.kids[0], names);
                let found = self.asked(&n.kids[0], names);
                names.extend(names::all(&n.val).map(|name| (name, by)));
                found.or_else(|| self.asked(&n.kids[1], names))
            }
            Kind::Match => {
                let by = self.copied(&n.kids[0], names);
                self.asked(&n.kids[0], names).or_else(|| {
                    n.kids[1..].iter().find_map(|arm| {
                        let scope = names.len();
                        bound(arm, by, names);
                        let found = arm.kids.iter().find_map(|k| self.asked(k, names));
                        names.truncate(scope);
                        found
                    })
                })
            }
            Kind::Call => self
                .asked_by(n, names)
                .or_else(|| self.in_arguments(n, names)),
            _ => n.kids.iter().find_map(|k| self.asked(k, names)),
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
        is_looked_at(s) || is_made || moves_on
    }

    /// The call itself, if it asks for the owners of a copy that it gets.
    fn asked_by(&self, n: &'n Node, names: &Names<'n>) -> Option<Asked<'n>> {
        let Some(Ty::Named(full, _)) = n.target.get() else {
            return None;
        };
        let params = &self.checker.sigs.function(full)?.params;
        if !self.checker.asks_owners(full, params) {
            return None;
        }
        n.kids.iter().zip(params).find_map(|(k, param)| {
            let ty = k.ty.get()?;
            let is_lent = matches!(param, Ty::Ref(..) | Ty::Slice(..));
            let by = self.copied(k, names)?;
            (is_lent && has_shared(self.checker.sigs, ty)).then_some((n, by))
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
            let sig = match of.target.get() {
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
    fn in_arguments(&self, n: &'n Node, names: &mut Names<'n>) -> Option<Asked<'n>> {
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
            let found = self.asked(k, names);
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
    /// Reports where a program asks how many owners a value has that is a copy here and lent in
    /// Rust: the copy is one more.
    pub(super) fn owners_of_copies(&mut self, f: &Node, cx: &Cx<'_>) {
        if self.sigs.runtime {
            return;
        }
        let walk = Walk { checker: self };
        let Some((n, by)) = walk.asked(&f.kids[3], &mut Vec::new()) else {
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
