//! Values that become ones of another type: what `?` does with an error, `.into()`,
//! `Name::from(x)`, and what stands where an `error` of any kind is called for.

use crate::ast::{Kind, Node};
use crate::defs::Signatures;
use crate::diag::Fix;
use crate::types::{as_text, Ty, ERROR, I128, U128};

use super::context::Cx;
use super::places::Looked;
use super::rust_kinds::U8;
use super::Checker;

/// The function that makes an `error` of another one. A place that calls for an `error` takes
/// any value, and lowering calls it there.
pub(crate) const ANY_ERROR: &str = "std::any_error";

/// The note on `T::from(x)` for a type parameter `T`. No function has this name.
pub(crate) const MADE_FROM: &str = "T::from";

/// The note on `x.into()` where that is `x` itself. No function has this name.
pub(crate) const SAME: &str = "the same";

/// The note on `place.as_ref()` where the value in the place can be copied, or taken out of it
/// without that being seen: it says no more than `place`.
pub(crate) const LOOKED_AT: &str = "looked at";

/// An error by which `?` leaves the function, when more is known about its type.
pub(super) struct Leaving<'a> {
    node: &'a Node,
    path: String,
    /// The error of what the function returns, and the one that there is.
    wanted: Ty,
    error: Ty,
}

/// Whether a value of type `got` is made an `error` where one is called for.
pub(super) fn becomes_error(want: Ty, got: Ty) -> bool {
    let is_known = !matches!(got, Ty::Infer(_) | Ty::Unit | Ty::Fn(..));
    want == ERROR && got != ERROR && is_known
}

/// Whether the value comes from a text that is read as what its place calls for.
fn is_read(n: &Node) -> bool {
    let is_one = matches!(n.val.as_str(), ".parse" | ".try_into");
    n.kind == Kind::Call && (is_one || n.kids.first().is_some_and(is_read))
}

impl<'s> Checker<'s> {
    // ---- `parse` ----------------------------------------------------------

    /// Looks whether the type is known by now of what is read from texts, and with it the
    /// type of the error.
    pub(super) fn settle_readings(&mut self, cx: &mut Cx<'_>) {
        for (ty, error, by) in std::mem::take(&mut cx.readings) {
            match cx.resolve(ty) {
                Ty::Infer(_) => cx.readings.push((ty, error, by)),
                known => {
                    if let Some(own) = self.sigs.error_of_reading(known, by) {
                        cx.unify(error, own);
                    }
                }
            }
        }
    }

    // ---- `?` --------------------------------------------------------------

    /// What the value before a `?` is called for as: `let n: i64 = text.parse()?;`
    pub(super) fn tried(value: &Node, want: Option<Ty>, cx: &mut Cx<'_>) -> Option<Ty> {
        let want = want.filter(|_| is_read(value))?;
        let error = cx.fresh();
        Some(Ty::with_args("result", &[want, error]))
    }

    /// Checks that the function can return the error that `n` leaves it with. The function
    /// that makes the one of the other is noted in `n`.
    pub(super) fn leave_with<'a>(&mut self, n: &'a Node, wanted: Ty, error: Ty, cx: &mut Cx<'a>) {
        self.settle_readings(cx);
        let (to, from) = (cx.resolve(wanted), cx.resolve(error));
        let is_open = matches!(from, Ty::Infer(_))
            && cx.readings.iter().any(|(_, e, _)| cx.resolve(*e) == from);
        if is_open && !matches!(to, Ty::Infer(_)) {
            let path = cx.path_str();
            cx.leaving.push(Leaving {
                node: n,
                path,
                wanted,
                error,
            });
            return;
        }
        if let Some(msg) = self.converted_error(n, wanted, error, cx) {
            self.error(cx, "E0802", n, msg, None);
        }
    }

    /// The same at the end of the function, for those that were not known.
    pub(super) fn settle_leaving<'a>(&mut self, cx: &mut Cx<'a>) {
        self.settle_readings(cx);
        for l in std::mem::take(&mut cx.leaving) {
            if let Some(msg) = self.converted_error(l.node, l.wanted, l.error, cx) {
                self.emit("E0802", msg, l.node.span, l.path, None);
            }
        }
    }

    /// Finds how an error becomes the wanted one; what is wrong if it cannot.
    fn converted_error<'a>(
        &mut self,
        n: &'a Node,
        wanted: Ty,
        error: Ty,
        cx: &mut Cx<'a>,
    ) -> Option<String> {
        let (to, from) = (cx.resolve(wanted), cx.resolve(error));
        if becomes_error(to, from) {
            cx.note_target(n, ANY_ERROR, &[from]);
            return None;
        }
        if let Some(function) = as_text(from).filter(|_| to == Ty::String) {
            cx.note_target(n, function, &[]);
            return None;
        }
        let sigs: &'s Signatures = self.sigs;
        if let Some((full, sig, args)) = sigs.conversion(from, to).filter(|_| to != from) {
            for effect in &sig.effects {
                self.need_effect(cx, n, full, effect);
            }
            cx.note_target(n, full, &args);
            return None;
        }
        if cx.unify(wanted, error) {
            return None;
        }
        let hint = match to {
            Ty::Named(owner, _) if !crate::types::BUILTIN_TYPES.contains(&owner) => format!(
                "; a function `fn {}::from(e: {}) -> {}` says how it becomes one, or `map_err` in front of the `?`",
                to.name(),
                from.name(),
                to.name()
            ),
            _ => format!("; turn it into a `{}` first, with `map_err`", to.name()),
        };
        Some(format!(
            "`?` would return the error `{}`, but the function returns `{}`{hint}",
            from.name(),
            cx.resolve(cx.ret).name(),
        ))
    }

    /// `PathBuf::from(text)` in place of `n`.
    pub(super) fn made_path(&self, text: &Node, n: &Node, cx: &Cx<'_>) -> Fix {
        let call = Node::new(Kind::Call, "PathBuf::from", vec![text.clone()]);
        self.swap(cx, n, &call, "make a path of the text".to_string())
    }

    // ---- `.into()` and `Name::from(x)` --------------------------------------

    /// `x.into()`: the value itself, or what the type its place calls for makes of it.
    pub(super) fn wanted_of<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let want = want.map(|t| cx.resolve(t));
        let hint = want.filter(|t| super::exprs::is_literal_for(&n.kids[0], *t));
        let mut looked = self.child(n, 0, cx, |c, a, cx| c.peel(a, hint, cx))?;
        let mut got = cx.resolve(looked.ty);
        if let Some(wide) = want.and_then(|to| self.widened_for(n, got, to, cx)) {
            (got, looked) = (cx.resolve(wide.ty), wide);
        }
        let Some(to) = want.filter(|t| !matches!(t, Ty::Infer(_))) else {
            return Some(self.stays(n, &looked, got, cx));
        };
        if let Some(found) = self.convert(n, got, to, &looked, cx) {
            return found;
        }
        let number = match (to, got) {
            (Ty::F64, _) if got.is_whole() || got == Ty::F32 => Some("to_f64"),
            (Ty::F32, _) if got.is_whole() => Some("to_f32"),
            (_, Ty::Bool) if to.is_whole() => Some("to_i64"),
            // Only a `u8` becomes a character, so that is what the number is.
            (Ty::Char, Ty::I64 | U8 | Ty::Unkinded(_)) if cx.unify(got, U8) => {
                Some("std::i64::to_char")
            }
            (U128, _) if got.is_whole() || matches!(got, Ty::Bool | Ty::Char) => Some("to_u128"),
            (I128, _) if got.is_whole() || matches!(got, Ty::Bool | Ty::Char) => Some("to_i128"),
            _ => None,
        };
        if let Some(function) = number {
            cx.note_target(n, function, &[]);
            return Some(to);
        }
        // `let x: i64 = n.into();` does not say what `n` is, which is an `i32` if nothing does.
        let is_open = matches!(got, Ty::Unkinded(_)) && to.is_whole();
        if is_open || cx.takes(n, to, got) {
            self.stays(n, &looked, got, cx);
            return Some(to);
        }
        if let (Some(function), Ty::Vec(_)) = (super::collector(to), got) {
            let call = Node::new(Kind::Call, function, vec![n.kids[0].clone()]);
            let how = format!("make a `{}` of the list", to.name());
            let msg = format!("expected `{}`, found `{}`", to.name(), got.name());
            let fix = self.swap(cx, n, &call, how);
            self.error(cx, "E0201", n, msg, Some(fix));
            return None;
        }
        // What `From` of Rust says of a character, of a text and of any value at all.
        let made = match to {
            Ty::String if got == Ty::Char => Some(".to_string"),
            Ty::Vec(Ty::Int(crate::types::Whole::U8)) if got == Ty::String => Some(".to_vec"),
            Ty::Named("option", [inner]) if super::calls::could_take(*inner, got) => Some("some"),
            _ => None,
        };
        if let Some(function) = made {
            let call = Node::new(Kind::Call, function, vec![n.kids[0].clone()]);
            let msg = format!("expected `{}`, found `{}`", to.name(), got.name());
            let fix = self.swap(cx, n, &call, format!("make a `{}` of it", to.name()));
            self.error(cx, "E0201", n, msg, Some(fix));
            return None;
        }
        if to == super::PATH && got == Ty::String {
            let msg = format!("expected `{}`, found `{}`", to.name(), got.name());
            let fix = self.made_path(&n.kids[0], n, cx);
            self.error(cx, "E0201", n, msg, Some(fix));
            return None;
        }
        let msg = format!(
            "nothing says how a `{}` becomes a `{}`{}",
            got.name(),
            to.name(),
            match to {
                Ty::Named(owner, _) if !crate::types::BUILTIN_TYPES.contains(&owner) => format!(
                    "; a function `fn {}::from(x: {}) -> {}` would",
                    to.name(),
                    got.name(),
                    to.name()
                ),
                _ => String::new(),
            }
        );
        self.error(cx, "E0201", n, msg, None);
        None
    }

    /// `x.into()` is `x`.
    fn stays<'a>(&mut self, n: &'a Node, looked: &Looked, got: Ty, cx: &mut Cx<'a>) -> Ty {
        cx.note_target(n, SAME, &[]);
        self.child(n, 0, cx, |c, a, cx| c.consume(a, looked, cx));
        got
    }

    /// The call `n` as one of the function that makes a `to` of its argument, a `got`. `None`
    /// when there is no such function.
    fn convert<'a>(
        &mut self,
        n: &'a Node,
        got: Ty,
        to: Ty,
        looked: &Looked,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        if got == to {
            return None;
        }
        if becomes_error(to, got) {
            cx.note_target(n, ANY_ERROR, &[got]);
            return Some(Some(ERROR));
        }
        let sigs: &'s Signatures = self.sigs;
        let (full, sig, args) = sigs.conversion(got, to)?;
        for effect in &sig.effects {
            self.need_effect(cx, n, full, effect);
        }
        cx.note_target(n, full, &args);
        let param = sig.params[0].subst(&sig.generics, &args);
        self.arguments(n, &[param], Some(looked.clone()), &[], cx);
        Some(Some(to))
    }

    /// `Json::from([1, 2])` for an `impl<T: Into<Json>> From<Vec<T>> for Json`: each value becomes
    /// a `Json` before the call. `at` is the argument, and `to` what each value becomes.
    pub(super) fn each_converted(
        &mut self,
        n: &Node,
        at: usize,
        got: Ty,
        to: Ty,
        cx: &mut Cx<'_>,
    ) -> bool {
        let inner = match got.target() {
            Ty::Named("option", [inner]) => Some(*inner),
            list => list.element(),
        };
        let Some(inner) = inner.map(|t| cx.resolve(t)) else {
            return false;
        };
        if inner == to || self.sigs.conversion(inner, to).is_none() {
            return false;
        }
        let Ty::Named(owner, _) = to else {
            return false;
        };
        let kind = match got.target() {
            Ty::Named(..) => Ty::with_args("option", &[to]),
            _ => Ty::Vec(to.leak()),
        };
        if self.sigs.conversion(kind, to).is_none() {
            return false;
        }
        let list = super::foreign::peeled(&n.kids[at]);
        let x = Node::new(Kind::Var, "x", vec![]);
        let made = Node::new(Kind::Call, format!("{owner}::from"), vec![x]);
        let body = Node::new(Kind::Block, "", vec![made]);
        let bind = Node::new(Kind::Bind, "x", vec![]);
        let each = Node::new(Kind::Lambda, "", vec![bind, body]);
        let mut better = n.clone();
        better.kids[at] = Node::new(Kind::Call, ".map", vec![list, each]);
        let how = format!("make a `{}` of each value first", to.name());
        let msg = format!(
            "nothing says how a `{}` becomes a `{}`",
            got.name(),
            to.name()
        );
        let fix = self.swap(cx, n, &better, how);
        self.error(cx, "E0201", n, msg, Some(fix));
        true
    }

    /// `Name::from(x)` for a type that is made of several others.
    pub(super) fn made_from<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        let owner = name.strip_suffix("::from").filter(|_| n.kids.len() == 1)?;
        let sigs: &'s Signatures = self.sigs;
        let full = sigs.find_type(owner, cx.module)?;
        let args: Vec<Ty> = sigs
            .type_def(full)?
            .generics
            .iter()
            .map(|_| cx.fresh())
            .collect();
        let to = Ty::with_args(full, &args);
        self.adopt(to, want, cx);
        let mut looked = match self.child(n, 0, cx, |c, a, cx| c.peel(a, None, cx)) {
            Some(looked) => looked,
            None => return Some(None),
        };
        let mut got = cx.resolve(looked.ty);
        let before = self.diags.len();
        if let Some(wide) = self.widened_for(n, got, cx.resolve(to), cx) {
            (got, looked) = (cx.resolve(wide.ty), wide);
        } else if self.diags.len() > before {
            return Some(None);
        }
        if sigs.conversion(got, to).is_none() && self.each_converted(n, 0, got, to, cx) {
            return Some(None);
        }
        // What the type is made of follows from the value.
        let (_, sig, own) = sigs.conversion(got, to)?;
        let made = sig.ret.subst(&sig.generics, &own);
        cx.unify(to, made);
        self.convert(n, got, cx.resolve(to), &looked, cx)
    }
}
