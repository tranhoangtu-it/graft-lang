//! Variables that get a value together: the parts of a tuple.

use super::flow::Var;
use super::values::Place;
use super::{Lowerer, R};
use crate::ir::Expr;
use crate::names;
use crate::types::Ty;

impl<'a> Lowerer<'a> {
    /// Declares the variables `text` names, which take over the value.
    pub(super) fn declare_all(&mut self, text: &'a str, ty: Ty, mut values: Vec<Expr>) -> R<()> {
        let Some(parts) = names::parts(text) else {
            let (name, _) = names::variable(text);
            if name != "_" {
                return self.declare(name, ty, values);
            }
            // Nobody wants it: it is freed right away.
            let mark = self.vars.len();
            self.kept(values, ty)?;
            return self.leave(mark);
        };
        if names::all(text).any(|n| n == "_") {
            self.hold_all(&mut values);
        }
        let shape = self.layouts.shape(ty)?;
        for (text, member) in parts.into_iter().zip(&shape.members) {
            let part = &member[0];
            let own = values[part.at..part.at + part.width].to_vec();
            self.declare_all(text, part.ty, own)?;
        }
        Ok(())
    }

    /// Declares the variables `text` names for a value that stays at its place, which can be
    /// read more than once. `seen` is the type the checker gave the value: one that is
    /// borrowed is looked at where it is, anything else is copied by `leaf`.
    pub(super) fn declare_seen(
        &mut self,
        text: &'a str,
        seen: Ty,
        place: Place,
        leaf: fn(&mut Self, &'a str, Ty, Place) -> R<()>,
    ) -> R<()> {
        let Some(parts) = names::parts(text) else {
            return if text == "_" {
                Ok(())
            } else {
                leaf(self, text, seen, place)
            };
        };
        let shape = self.layouts.shape(seen.target())?;
        for (text, member) in parts.into_iter().zip(&shape.members) {
            let part = &member[0];
            let ty = match seen {
                Ty::Ref(_, true) if part.ty != Ty::Unit => Ty::Ref(part.ty.leak(), true),
                Ty::Ref(_, false) if self.layouts.is_owned(part.ty) => {
                    Ty::Ref(part.ty.leak(), false)
                }
                _ => part.ty,
            };
            let place = self.part(&place, part);
            self.declare_seen(text, ty, place, leaf)?;
        }
        Ok(())
    }

    /// Another name for a place, or a variable with a copy of what is there.
    pub(super) fn name_place(&mut self, name: &'a str, seen: Ty, place: Place) -> R<()> {
        if let Ty::Ref(ty, _) = seen {
            let place = self.steady_place(place);
            self.vars.push(Var::plain(name, *ty, place));
            return Ok(());
        }
        let values = self.read(place, seen)?;
        self.declare(name, seen, values)
    }
}
