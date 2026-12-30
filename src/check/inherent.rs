//! Which function a method is that a number has by itself in Rust and that a trait of the
//! program gives it as well.

use crate::ast::{Kind, Node};
use crate::defs::without_types;
use crate::inherent::{by_itself, Held};
use crate::types::Ty;

use super::context::Cx;
use super::places::Looked;
use super::Checker;
impl Checker<'_> {
    /// Whether the method called in `n` on a value of type `ty` is one that the type has by
    /// itself in Rust, although the program has one of that name for it by a trait.
    pub(super) fn is_by_itself(&self, n: &Node, ty: Ty, cx: &Cx<'_>) -> bool {
        // Only a program that gives something to types of the library has to look.
        if self.sigs.impls.is_empty() {
            return false;
        }
        let Some(name) = without_types(&n.val).0.strip_prefix('.') else {
            return false;
        };
        let own = self.sigs.own_name(ty, name);
        let own = own.and_then(|full| Some((self.sigs.function(&full)?, full)));
        let is_inside = own.as_ref().is_some_and(|(_, full)| *full == cx.f.val);
        let Some(takes) = by_itself(ty, name, is_inside) else {
            return false;
        };
        let Some((sig, _)) = own.filter(|_| !is_inside) else {
            return true;
        };
        // `impl f64 { .. }` is no Rust, and says that this one is meant.
        if self.sigs.trait_with(name).is_none() {
            return false;
        }
        let given = match n.kids.first() {
            Some(x) if x.kind == Kind::Var => {
                let var = cx.lookup(&x.val).and_then(|var| cx.vars[var].ty);
                var.map_or(Held::Value, |t| Held::of(cx.resolve(t)))
            }
            _ => Held::Value,
        };
        let own = sig.params.first().map_or(Held::Value, |p| Held::of(*p));
        takes.turn(given) <= own.turn(given)
    }

    /// Reports a method that a type has by itself in Rust and not here, where only the one of a
    /// trait is there. False when it is something else.
    pub(super) fn lacks_itself(&mut self, n: &Node, first: &Looked, cx: &mut Cx<'_>) -> bool {
        let ty = cx.resolve(first.ty);
        let name = without_types(&n.val).0.trim_start_matches('.');
        let own = self.sigs.own_name(ty, name);
        let Some(own) = own.filter(|f| self.sigs.function(f).is_some()) else {
            return false;
        };
        if !self.is_by_itself(n, ty, cx) {
            return false;
        }
        let of = ty.name();
        let Some(by) = self.sigs.trait_with(name).filter(|_| own != cx.f.val) else {
            let msg = format!(
                "in Rust `{name}` here is the function that `{of}` has by itself, not the one being written, and Graft has none; write out what it does"
            );
            self.error(cx, "E0102", n, msg, None);
            return true;
        };
        let msg = format!(
            "in Rust `{name}` here is the function that `{of}` has by itself, not the one of `{by}`, and Graft has none; the one of the trait is `{by}::{name}`"
        );
        let mut better = n.clone();
        better.val = format!("{by}::{name}");
        // Whether that gives what Rust gives is for whoever wrote the two to say.
        let fix = self.swap(cx, n, &better, format!("call the one of `{by}`"));
        self.error(cx, "E0102", n, msg, Some(fix.guess()));
        true
    }
}
