//! What can be done with a value of any type: compare, hash, copy and free it.
//!
//! These work on the word that stands for a value which is only looked at, see
//! `Lowerer::borrowed`. What takes more than a few instructions is a function of
//! its own for the type, see `glue.rs`.

use super::values::Place;
use super::{Lowerer, R};
use crate::instance::{Glue, Instance};
use crate::ir::{Bin, Callee, Expr, Stmt};
use crate::layout::Part;
use crate::types::{end_and_copy, Ty, BIG, BUILTIN_TYPES, I128, ORDERING, SOCKET, U128, U64};

/// What `partial_cmp` gives.
const PARTIAL: Ty = Ty::Named("option", &[ORDERING]);

/// The order of two values that stand in none, as a number with no point does to any other.
/// It is below 0, so only `<` and `<=` have to ask for it, and no order of two texts or
/// lists comes that far.
const APART: i64 = i64::MIN;

/// The type whose functions serve this one: every list is looked at the same way.
pub(super) fn looked_at(ty: Ty) -> Ty {
    match ty {
        Ty::Arr(e, _) | Ty::Slice(e, _) => Ty::Vec(e),
        ty => ty,
    }
}

/// A word as a number of the kind `to`.
pub(super) fn fit(to: Ty, word: Expr) -> Expr {
    let Ty::Int(kind) = to else {
        return word;
    };
    let unused = i64::from(64 - kind.bits());
    match word {
        word if kind.bits() == 64 => word,
        Expr::Const(v) => Expr::Const(kind.fit(v)),
        word if kind.is_signed() => {
            let high = Expr::bin(Bin::Shl, word, Expr::Const(unused));
            Expr::bin(Bin::Shr, high, Expr::Const(unused))
        }
        word => Expr::bin(Bin::And, word, Expr::Const(kind.fit(-1))),
    }
}

/// The function of the library that rounds an `f64` to one an `f32` can hold.
pub(super) const ROUNDED: &str = "__rounded_short";

impl Lowerer<'_> {
    pub(super) fn glue_call(&mut self, glue: Glue, ty: Ty, args: Vec<Expr>) -> Expr {
        let symbol = self.need(Instance::Glue(glue, ty));
        Expr::call(&symbol, args)
    }

    /// Whether the values are numbers that say it all, such as those of an enum
    /// that holds nothing.
    pub(super) fn is_number(&self, ty: Ty) -> R<bool> {
        Ok(match ty {
            Ty::I64 | Ty::Int(_) | Ty::Bool | Ty::Char | Ty::Fn(..) => true,
            Ty::Named(..) => {
                let shape = self.layouts.shape(ty)?;
                shape.is_enum && shape.width == 1
            }
            _ => false,
        })
    }

    /// 1 when the values are equal, else 0.
    pub(super) fn equal(&mut self, ty: Ty, a: Expr, b: Expr) -> R<Expr> {
        if let Some((inner, _)) = ty.behind() {
            let (a, b) = (self.seen_behind(a, inner)?, self.seen_behind(b, inner)?);
            return self.equal(inner, a, b);
        }
        if let Some(call) = self.own_relation(ty, "eq", &a, &b) {
            return Ok(call);
        }
        if self.is_number(ty)? {
            return Ok(Expr::bin(Bin::Eq, a, b));
        }
        Ok(match ty {
            Ty::Unit => Expr::Const(1),
            Ty::F64 | Ty::F32 => Expr::bin(Bin::FEq, a, b),
            Ty::String => self.runtime("__same_text", vec![a, b]),
            U128 | I128 => self.wide_same(a, b)?,
            Ty::Named("map", types) => self.library("__same_map", types, vec![a, b]),
            Ty::Named(name @ ("deque" | "heap" | "BTreeMap" | "BTreeSet"), types) => {
                let function = match name {
                    "heap" => "__same_heap",
                    "BTreeMap" => "__same_btree_map",
                    "BTreeSet" => "__same_btree_set",
                    _ => "__same_deque",
                };
                self.library(function, types, vec![a, b])
            }
            Ty::Dyn(..) => self.uncompared(ty),
            _ => self.glue_call(Glue::Equal, looked_at(ty), vec![a, b]),
        })
    }

    /// Whether two values of a type can stand in no order to each other: there is a number
    /// with a point among their parts, which may be no number, or the program has a
    /// `partial_cmp` for one of them that need not answer.
    pub(super) fn can_be_apart(&self, ty: Ty) -> bool {
        self.apart_in(ty, &mut Vec::new())
    }

    fn apart_in(&self, ty: Ty, seen: &mut Vec<Ty>) -> bool {
        match ty {
            Ty::F64 | Ty::F32 => true,
            Ty::Vec(e) | Ty::Arr(e, _) | Ty::Slice(e, _) | Ty::Ref(e, _) => self.apart_in(*e, seen),
            Ty::Named(name, args) => {
                if self.own_of(ty, "cmp").is_some() || seen.contains(&ty) {
                    return false;
                }
                if self.own_of(ty, "partial_cmp").is_some() {
                    return true;
                }
                seen.push(ty);
                let Some(def) = self.types.type_def(name) else {
                    return args.iter().any(|a| self.apart_in(*a, seen));
                };
                let slots = def.members.iter().flat_map(|m| &m.slots);
                slots
                    .map(|s| self.types.filled(s.ty, &def.generics, args))
                    .any(|t| self.apart_in(t, seen))
            }
            _ => false,
        }
    }

    /// `a < b` or `a <= b` by the order of the two, which holds for neither when they stand
    /// in no order.
    pub(super) fn ordered(&mut self, how: Bin, ty: Ty, mut order: Expr) -> Expr {
        if !matches!(how, Bin::Lt | Bin::Le) || !self.can_be_apart(ty) {
            return Expr::bin(how, order, Expr::Const(0));
        }
        self.hold(&mut order);
        let is_known = Expr::bin(Bin::Ne, order.clone(), Expr::Const(APART));
        Expr::bin(Bin::And, Expr::bin(how, order, Expr::Const(0)), is_known)
    }

    /// Negative, 0 or positive as `a` is less than, the same as or more than `b`, and
    /// [`APART`] where they are neither.
    pub(super) fn order(&mut self, ty: Ty, a: Expr, b: Expr) -> R<Expr> {
        if let Some((inner, _)) = ty.behind() {
            let (a, b) = (self.seen_behind(a, inner)?, self.seen_behind(b, inner)?);
            return self.order(inner, a, b);
        }
        // `Less`, `Equal` and `Greater` are 0, 1 and 2.
        if let Some(call) = self.own_relation(ty, "cmp", &a, &b) {
            return Ok(Expr::bin(Bin::Sub, call, Expr::Const(1)));
        }
        if let (Some(function), Ty::Named(_, types)) = (self.own_of(ty, "partial_cmp"), ty) {
            let callee = Callee::Fn(self.symbol_of(function, types));
            let mut words = self.result_of(callee, vec![a, b], PARTIAL)?;
            self.hold_all(&mut words);
            let [is_some, order] = words.as_slice() else {
                return super::internal("an `option` of other than two words");
            };
            let from_zero = Expr::bin(Bin::Sub, order.clone(), Expr::Const(1));
            let known = Expr::bin(Bin::Mul, from_zero, is_some.clone());
            let is_none = Expr::bin(Bin::Eq, is_some.clone(), Expr::Const(0));
            let apart = Expr::bin(Bin::Mul, is_none, Expr::Const(APART));
            return Ok(Expr::bin(Bin::Add, known, apart));
        }
        if self.is_number(ty)? {
            let (less, greater) = match ty {
                U64 => (Bin::Ult, Bin::Ugt),
                _ => (Bin::Lt, Bin::Gt),
            };
            return Ok(self.sign(less, greater, a, b));
        }
        Ok(match ty {
            Ty::Unit => Expr::Const(0),
            Ty::F64 | Ty::F32 => {
                let mut both = [a, b];
                self.hold_all(&mut both);
                let [a, b] = both;
                let is = |how: Bin| Expr::bin(how, a.clone(), b.clone());
                let order = Expr::bin(Bin::Sub, is(Bin::FGt), is(Bin::FLt));
                // What is neither less nor greater and yet not the same is no number.
                let either = Expr::bin(Bin::Add, is(Bin::FGt), is(Bin::FLt));
                let is_apart = Expr::bin(Bin::Sub, is(Bin::FNe), either);
                let apart = Expr::bin(Bin::Mul, is_apart, Expr::Const(APART));
                Expr::bin(Bin::Add, order, apart)
            }
            Ty::String => self.runtime("__order_text", vec![a, b]),
            U128 | I128 => self.wide_order(ty, a, b)?,
            BIG => self.runtime("__order_big", vec![a, b]),
            Ty::Named("Reverse", _) => self.glue_call(Glue::Order, ty, vec![b, a]),
            Ty::Named(name @ ("deque" | "heap" | "BTreeMap" | "BTreeSet"), types) => {
                let function = match name {
                    "heap" => "__order_heap",
                    "BTreeMap" => "__order_btree_map",
                    "BTreeSet" => "__order_btree_set",
                    _ => "__order_deque",
                };
                self.library(function, types, vec![a, b])
            }
            Ty::Dyn(..) => self.uncompared(ty),
            _ => self.glue_call(Glue::Order, looked_at(ty), vec![a, b]),
        })
    }

    /// The function of this name that the program has for the values of a type.
    pub(super) fn own_of(&self, ty: Ty, function: &str) -> Option<&'static str> {
        match ty {
            Ty::Named(name, _) if !BUILTIN_TYPES.contains(&name) => self.own(name, function),
            Ty::Dyn(name, _) => self.own(name, function),
            _ => None,
        }
    }

    /// A call of the function by which the program compares values of a type.
    fn own_relation(&mut self, ty: Ty, function: &str, a: &Expr, b: &Expr) -> Option<Expr> {
        let (Some(function), Ty::Named(_, types) | Ty::Dyn(_, types)) =
            (self.own_of(ty, function), ty)
        else {
            return None;
        };
        let symbol = self.symbol_of(function, types);
        Some(Expr::call(&symbol, vec![a.clone(), b.clone()]))
    }

    pub(super) fn hash(&mut self, ty: Ty, a: Expr) -> R<Expr> {
        if let Some((inner, _)) = ty.behind() {
            let a = self.seen_behind(a, inner)?;
            return self.hash(inner, a);
        }
        // What `impl Hash` gives to a hasher says which values can be equal.
        if let Some(fed) = self.fed_by_program(ty, &a)? {
            return Ok(self.runtime("__hash_text", vec![fed]));
        }
        if self.is_number(ty)? {
            return Ok(self.runtime("__hash_word", vec![a]));
        }
        Ok(match ty {
            Ty::Unit => Expr::Const(0),
            Ty::F64 | Ty::F32 => self.runtime("__hash_float", vec![a]),
            Ty::String => self.runtime("__hash_text", vec![a]),
            Ty::Named("map", types) => self.library("__hash_map", types, vec![a]),
            Ty::Named(name @ ("deque" | "heap" | "BTreeMap" | "BTreeSet"), types) => {
                let function = match name {
                    "heap" => "__hash_heap",
                    "BTreeMap" => "__hash_btree_map",
                    "BTreeSet" => "__hash_btree_set",
                    _ => "__hash_deque",
                };
                self.library(function, types, vec![a])
            }
            Ty::Dyn(..) => self.uncompared(ty),
            _ => self.glue_call(Glue::Hash, looked_at(ty), vec![a]),
        })
    }

    /// The same where the program says that a copy is made: a function `clone` of its own runs.
    pub(super) fn told_copy(&mut self, ty: Ty, place: Place) -> R<Vec<Expr>> {
        let around = std::mem::replace(&mut self.is_told, true);
        let made = self.clone_of(ty, place);
        self.is_told = around;
        made
    }

    /// The words of a copy that owns itself. A borrowed list is copied to a `vec`.
    pub(super) fn clone_of(&mut self, ty: Ty, place: Place) -> R<Vec<Expr>> {
        if !self.is_told {
            if let Some(one) = self.types.counted_in(ty) {
                return self.no_copy_of(one);
            }
        }
        match ty {
            Ty::String => {
                let text = place.word(0);
                return Ok(vec![self.runtime("__clone_text", vec![text])]);
            }
            Ty::Vec(e) | Ty::Arr(e, _) | Ty::Slice(e, _) => {
                let list = place.word(0);
                if self.layouts.is_owned(*e) {
                    return Ok(vec![self.glue_call(Glue::Clone, Ty::Vec(e), vec![list])]);
                }
                let step = Expr::Const(8 * self.layouts.stride(*e)? as i64);
                return Ok(vec![self.runtime("__copy_list", vec![list, step])]);
            }
            Ty::Named(SOCKET, _) => {
                let socket = place.word(0);
                return Ok(vec![self.runtime("__clone_socket", vec![socket])]);
            }
            _ => {}
        }
        if !self.layouts.is_owned(ty) {
            return self.read(place, ty);
        }
        if ty.handle().is_some() {
            return Ok(vec![self.clone_handle(ty, place.word(0))?]);
        }
        let word = self.borrowed(place, ty)?;
        let callee = Callee::Fn(self.need(Instance::Glue(Glue::Clone, ty)));
        self.result_of(callee, vec![word], ty)
    }

    /// Frees everything a value owns. What was moved away reads as zero, and that
    /// frees nothing.
    pub(super) fn drop_value(&mut self, place: &Place, ty: Ty) -> R<()> {
        let is_literal = matches!(place, Place::Words(w) if matches!(w[..], [Expr::Text(_)]));
        if is_literal || !self.layouts.is_owned(ty) {
            return Ok(());
        }
        if let Ty::Named(SOCKET, _) = ty {
            let call = self.runtime("__drop_socket", vec![place.word(0)]);
            self.out.push(Stmt::Do(call));
            return Ok(());
        }
        let owned_elements = matches!(ty, Ty::Vec(e) if self.layouts.is_owned(*e));
        if matches!(ty, Ty::String | Ty::Vec(_)) && !owned_elements {
            let call = self.runtime("__drop_list", vec![place.word(0)]);
            self.out.push(Stmt::Do(call));
            return Ok(());
        }
        if ty.handle().is_some() {
            let call = self.drop_handle(ty, place.word(0))?;
            self.out.push(Stmt::Do(call));
            return Ok(());
        }
        // The elements of a deque end in the order they stand in, see `drop_glue`.
        let is_deque = matches!(ty, Ty::Named("deque", [e]) if self.layouts.is_owned(*e));
        let has_end = is_deque || end_and_copy(ty).is_some() || self.types.destructor(ty).is_some();
        if let (Ty::Named(..), Place::Words(_), false) = (ty, place, has_end) {
            let shape = self.layouts.shape(ty)?;
            if !shape.is_enum {
                return self.drop_parts(place, &shape.members);
            }
        }
        let word = self.borrowed(place.clone(), ty)?;
        let call = self.glue_call(Glue::Drop, ty, vec![word]);
        self.out.push(Stmt::Do(call));
        Ok(())
    }

    pub(super) fn drop_parts(&mut self, whole: &Place, members: &[Vec<Part>]) -> R<()> {
        for part in members.iter().flatten() {
            self.drop_part(whole, part)?;
        }
        Ok(())
    }

    /// Frees what a part of a struct or a variant owns, and its heap cell.
    pub(super) fn drop_part(&mut self, whole: &Place, part: &Part) -> R<()> {
        if !part.in_cell {
            let place = self.part(whole, part);
            return self.drop_value(&place, part.ty);
        }
        let cell = self.steady(whole.word(part.at));
        let stmts = self.aside(|s| {
            s.drop_value(&Place::at(cell.clone()), part.ty)?;
            let free = s.runtime("__free", vec![cell.clone()]);
            s.out.push(Stmt::Do(free));
            Ok(())
        })?;
        self.out.push(Stmt::If(cell, stmts, Vec::new()));
        Ok(())
    }
}
