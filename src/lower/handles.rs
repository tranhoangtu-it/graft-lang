//! Values that lead to something others may know as well: what an `arc` shares, what a lock
//! that is held keeps from others. The library says what a copy of one is and what happens at
//! its end; here they stand for what is behind them.

use super::exprs::Spot;
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::Node;
use crate::ir::Expr;
use crate::types::{intern, Ty, BEHIND};

impl Lowerer<'_> {
    /// What the handle at a place leads to.
    fn behind(&mut self, spot: Spot, inner: Ty) -> Spot {
        let base = self.steady(spot.place.word(0));
        Spot {
            place: Place::Memory {
                base,
                offset: BEHIND,
            },
            ty: inner,
            owner: None,
            held: false,
        }
    }

    /// What is behind the handle at a place, up to a value of the type `wanted`.
    pub(super) fn through(&mut self, spot: Spot, wanted: Ty) -> Spot {
        let mut spot = spot;
        while let Some((inner, _)) = spot.ty.behind().filter(|_| spot.ty != wanted) {
            spot = self.behind(spot, inner);
        }
        spot
    }

    /// The type of the value an expression gives, and that of what it stands for if that is
    /// behind it.
    pub(super) fn made(&self, n: &Node) -> R<(Ty, Option<Ty>)> {
        match n.ty.behind() {
            Some((handle, value)) => Ok((self.concrete(handle), Some(self.concrete(value)))),
            None => Ok((self.ty(n)?, None)),
        }
    }

    /// What is behind a handle, whose fields are asked for.
    pub(super) fn through_all(&mut self, spot: Spot) -> Spot {
        self.through(spot, Ty::Unit)
    }

    /// The value behind the word of a handle that is only looked at.
    pub(super) fn seen_behind(&mut self, word: Expr, inner: Ty) -> R<Expr> {
        let base = self.steady(word);
        let place = Place::Memory {
            base,
            offset: BEHIND,
        };
        self.borrowed(place, inner)
    }

    /// A handle to the same thing.
    pub(super) fn clone_handle(&mut self, ty: Ty, word: Expr) -> R<Expr> {
        match ty {
            Ty::Named(name @ ("arc" | "weak" | "sender" | "refcell" | "cell"), types) => {
                Ok(self.library(intern(&format!("__clone_{name}")), types, vec![word]))
            }
            _ => self.no_copy_of(ty),
        }
    }

    pub(super) fn no_copy_of<X>(&self, ty: Ty) -> R<X> {
        Err(format!(
            "`{}` makes a copy of a `{}`, which has one owner; hand it on, or share it with `Arc`",
            self.title,
            ty.name()
        ))
    }

    /// What happens at the end of a handle.
    pub(super) fn drop_handle(&mut self, ty: Ty, word: Expr) -> R<Expr> {
        let Ty::Named(name, types) = ty else {
            return internal("a handle without a name");
        };
        Ok(self.library(intern(&format!("__drop_{name}")), types, vec![word]))
    }

    /// The handle written the way `{:?}` does.
    pub(super) fn show_handle(&mut self, out: Expr, ty: Ty, word: Expr) -> R<Expr> {
        let Ty::Named(name, types) = ty else {
            return internal("a handle without a name");
        };
        let known = matches!(
            name,
            "mutex" | "rwlock" | "atomic" | "once_lock" | "refcell" | "cell"
        );
        if known {
            let function = intern(&format!("__show_{name}"));
            return Ok(self.library(function, types, vec![out, word]));
        }
        self.discard(vec![word]);
        let text = match name {
            "weak" => "(Weak)",
            "condvar" => "Condvar { .. }",
            "barrier" => "Barrier { .. }",
            "sender" => "Sender { .. }",
            "receiver" => "Receiver { .. }",
            "joiner" => "JoinHandle { .. }",
            "poisoned" => "PoisonError { .. }",
            _ => "<fn>",
        };
        Ok(self.runtime("__add", vec![out, Expr::Text(text.to_string())]))
    }
}
