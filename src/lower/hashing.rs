//! What a value gives to a hasher, as `#[derive(Hash)]` and the library of Rust have it: the
//! functions of `Hasher` with their numbers, one after the other. `hasher.gft` keeps them.

use super::values::Place;
use super::{Lowerer, R};
use crate::defs::FED;
use crate::instance::Glue;
use crate::ir::{Bin, Expr, Local};
use crate::types::{Ty, Whole, I128, ORDERING, U128};

/// The number by which `hasher.gft` knows the function of `Hasher` for a kind of number.
fn code_of(kind: Whole) -> i64 {
    let size = match kind.bits() {
        8 => 2,
        16 => 3,
        32 => 4,
        _ => 5,
    };
    size + if kind.is_signed() { 8 } else { 0 }
}

impl Lowerer<'_> {
    /// What the function of the program for `Hash` gives for a value, if its type has one.
    pub(super) fn fed_by_program(&mut self, ty: Ty, value: &Expr) -> R<Option<Expr>> {
        let (Some(function), Ty::Named(_, types)) = (self.own_of(ty, FED), ty) else {
            return Ok(None);
        };
        let symbol = self.symbol_of(function, types);
        let made = Expr::call(&symbol, vec![value.clone()]);
        // A hasher is the text that it keeps.
        Ok(Some(self.kept(vec![made], Ty::String)?.place.word(0)))
    }

    /// The string `out` with what the value gives to a hasher at its end.
    pub(super) fn fed(&mut self, out: Expr, ty: Ty, value: Expr) -> R<Expr> {
        if let Some((inner, _)) = ty.behind() {
            let value = self.seen_behind(value, inner)?;
            return self.fed(out, inner, value);
        }
        if self.own_of(ty, FED).is_some() {
            let mut held = [out, value];
            self.hold_all(&mut held);
            let [out, value] = held;
            let Some(more) = self.fed_by_program(ty, &value)? else {
                return super::internal("no `Hash` for a type that has one");
            };
            return Ok(self.runtime("__add", vec![out, more]));
        }
        let int = |s: &mut Self, value: Expr, code: i64| {
            s.runtime("__feed_int", vec![out.clone(), value, Expr::Const(code)])
        };
        Ok(match ty {
            Ty::Unit => out,
            Ty::I64 | Ty::Unkinded(_) => int(self, value, 13),
            Ty::Int(kind) => int(self, value, code_of(kind)),
            Ty::Bool => int(self, value, 2),
            Ty::Char => int(self, value, 4),
            // Its variants are -1, 0 and 1 in a byte.
            ORDERING => int(self, Expr::bin(Bin::Sub, value, Expr::Const(1)), 10),
            Ty::String => self.runtime("__feed_text", vec![out, value]),
            U128 | I128 => {
                let mut held = [out];
                self.hold_all(&mut held);
                let [out] = held;
                let place = self.lent(value, ty)?;
                let words = [place.word(0), place.word(1)];
                let [high, low] = words;
                let code = Expr::Const(if ty == I128 { 14 } else { 6 });
                self.runtime("__feed_wide", vec![out, high, low, code])
            }
            Ty::Named("deque", types) => self.library("__feed_deque", types, vec![out, value]),
            Ty::Named("BTreeMap", types) => {
                self.library("__feed_btree_map", types, vec![out, value])
            }
            Ty::Named("BTreeSet", types) => {
                self.library("__feed_btree_set", types, vec![out, value])
            }
            Ty::Vec(_) | Ty::Arr(..) | Ty::Slice(..) => {
                self.glue_call(Glue::Feed, super::types::looked_at(ty), vec![out, value])
            }
            Ty::Named(name, _)
                if !matches!(
                    name,
                    "map" | "set" | "heap" | "BinaryHeap" | "big" | "range"
                ) && !name.starts_with("std::")
                    && ty.handle().is_none()
                    && self.types.type_def(name).is_some() =>
            {
                self.glue_call(Glue::Feed, ty, vec![out, value])
            }
            _ => {
                return Err(format!(
                    "a `{}` gives nothing to a hasher, as it has no `Hash` in Rust",
                    ty.name()
                ))
            }
        })
    }

    pub(super) fn feed_glue(&mut self, ty: Ty, out: Local, value: Expr) -> R<()> {
        if let Ty::Vec(elem) = ty {
            let count = value.clone().len();
            let word = int_word(self, out, count, 5);
            self.set(out, word);
            let size = match *elem {
                Ty::I64 => Some(8),
                Ty::Int(kind) => Some(i64::from(kind.bits()) / 8),
                U128 | I128 => Some(16),
                _ => None,
            };
            if let Some(size) = size {
                // All bytes of a list of numbers go there at once.
                let start = self.runtime("__add_byte", vec![Expr::Get(out), Expr::Const(1)]);
                self.set(out, start);
                let bytes = Expr::bin(Bin::Mul, value.clone().len(), Expr::Const(size));
                let words = vec![Expr::Get(out), bytes, Expr::Const(8)];
                let start = self.runtime("__feed_bits", words);
                self.set(out, start);
            }
            self.for_elements(value, *elem, |s, at| {
                let place = Place::at(at);
                let more = match size {
                    Some(16) => {
                        let words = vec![Expr::Get(out), place.word(1), Expr::Const(8)];
                        let low = s.runtime("__feed_bits", words);
                        s.set(out, low);
                        s.runtime(
                            "__feed_bits",
                            vec![Expr::Get(out), place.word(0), Expr::Const(8)],
                        )
                    }
                    Some(size) => {
                        let word = s.borrowed(place, *elem)?;
                        s.runtime("__feed_bits", vec![Expr::Get(out), word, Expr::Const(size)])
                    }
                    None => {
                        let word = s.borrowed(place, *elem)?;
                        s.fed(Expr::Get(out), *elem, word)?
                    }
                };
                s.set(out, more);
                Ok(())
            })?;
            self.return_word(Expr::Get(out));
            return Ok(());
        }
        let place = self.lent(value.clone(), ty)?;
        let tag = self.tag(ty, &place)?;
        if self.layouts.shape(ty)?.members.len() > 1 && self.layouts.shape(ty)?.is_enum {
            // The number of the variant, which the program can say.
            let number = match self.own_of(ty, crate::parser::NUMBER) {
                Some(function) => {
                    let symbol = self.symbol_of(function, &[]);
                    Expr::call(&symbol, vec![value])
                }
                None => tag.clone(),
            };
            let word = int_word(self, out, number, 13);
            self.set(out, word);
        }
        self.for_members(ty, &tag, |s, _, parts| {
            for p in parts {
                let at = s.part(&place, p);
                let word = s.borrowed(at, p.ty)?;
                let more = s.fed(Expr::Get(out), p.ty, word)?;
                s.set(out, more);
            }
            Ok(())
        })?;
        self.return_word(Expr::Get(out));
        Ok(())
    }
}

fn int_word(s: &mut Lowerer<'_>, out: Local, value: Expr, code: i64) -> Expr {
    s.runtime("__feed_int", vec![Expr::Get(out), value, Expr::Const(code)])
}
