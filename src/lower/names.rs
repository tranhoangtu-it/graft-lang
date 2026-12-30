//! Variables that get a value together: the parts of a tuple.

use super::flow::Var;
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ir::{Bin, Expr, Stmt};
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
        if names::is_list(text) {
            return self.declare_elements(text, ty, &mut values, false);
        }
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
            return match names::variable(text) {
                ("_", _) => Ok(()),
                (name, _) => leaf(self, name, seen, place),
            };
        };
        if names::is_list(text) {
            return self.elements_seen(&parts, seen, place, leaf);
        }
        let shape = self.layouts.shape(seen.target())?;
        for (text, member) in parts.into_iter().zip(&shape.members) {
            let part = &member[0];
            let ty = match seen {
                _ if matches!(part.ty, Ty::Ref(..)) => part.ty,
                Ty::Ref(_, true) if part.ty != Ty::Unit => Ty::Ref(part.ty.leak(), true),
                Ty::Ref(_, false) if self.layouts.is_owned(part.ty) => {
                    Ty::Ref(part.ty.leak(), false)
                }
                _ => part.ty,
            };
            let place = self.part(&place, part);
            let place = self.lent_there(part.ty, place)?;
            self.declare_seen(text, ty, place, leaf)?;
        }
        Ok(())
    }

    /// Stops the program unless the list has `count` elements.
    fn as_many(&mut self, list: &Expr, count: usize) {
        let mut words = vec![list.clone().len(), Expr::Const(count as i64)];
        words.extend(self.blame_line(self.names_line));
        let wrong = self.runtime("__names_error", words);
        let fits = Expr::bin(Bin::Eq, list.clone().len(), Expr::Const(count as i64));
        self.out
            .push(Stmt::If(fits, Vec::new(), vec![Stmt::Do(wrong)]));
    }

    /// Takes a list apart: its elements go to variables. Those without a name are kept as long
    /// as these if they stay.
    pub(super) fn declare_elements(
        &mut self,
        text: &'a str,
        ty: Ty,
        values: &mut [Expr],
        stay: bool,
    ) -> R<()> {
        let (Some(parts), Some(elem), [list]) = (names::parts(text), ty.element(), values) else {
            return internal("this is no list");
        };
        self.hold(list);
        self.as_many(list, parts.len());
        let stride = self.layouts.stride(elem)?;
        let mut elements = Vec::with_capacity(parts.len());
        for i in 0..parts.len() {
            let place = Place::at(list.clone()).part(1 + i * stride, stride);
            let mut words = self.read(place, elem)?;
            for w in &mut words {
                self.hold(w);
            }
            elements.push(words);
        }
        // Only the memory of the list goes: what was in it has other owners now.
        let free = self.runtime("__drop_list", vec![list.clone()]);
        self.out.push(Stmt::Do(free));
        if stay {
            for (part, words) in parts.iter().zip(&elements).filter(|(p, _)| **p == "_") {
                self.declare_given(part, elem, words.clone())?;
            }
            elements = elements
                .into_iter()
                .zip(&parts)
                .filter(|(_, p)| **p != "_")
                .map(|(w, _)| w)
                .collect();
        }
        let named = parts.into_iter().filter(|p| !stay || *p != "_");
        for (part, words) in named.zip(elements) {
            match stay {
                true => self.declare_given(part, elem, words)?,
                false => self.declare_all(part, elem, words)?,
            }
        }
        Ok(())
    }

    /// Names for the elements of a list that stays where it is.
    fn elements_seen(
        &mut self,
        parts: &[&'a str],
        seen: Ty,
        place: Place,
        leaf: fn(&mut Self, &'a str, Ty, Place) -> R<()>,
    ) -> R<()> {
        let Some(elem) = seen.target().element() else {
            return internal("this is no list");
        };
        let list = self.steady(place.word(0));
        self.as_many(&list, parts.len());
        let stride = self.layouts.stride(elem)?;
        let ty = match seen {
            Ty::Ref(_, true) if elem != Ty::Unit => Ty::Ref(elem.leak(), true),
            _ if self.layouts.is_owned(elem) => Ty::Ref(elem.leak(), false),
            _ => elem,
        };
        for (i, part) in parts.iter().enumerate() {
            let place = Place::at(list.clone()).part(1 + i * stride, stride);
            self.declare_seen(part, ty, place, leaf)?;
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
