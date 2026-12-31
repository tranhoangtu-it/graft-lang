//! The functions the compiler writes for a type.

use super::types::looked_at;
use super::values::Place;
use super::{add, internal, Lowerer, R};
use crate::instance::{Glue, Instance};
use crate::ir::{Bin, Callee, Expr, Func, Local, Stmt};
use crate::layout::Part;
use crate::types::{end_and_copy, Ty};

impl Lowerer<'_> {
    pub(super) fn glue(&mut self, glue: Glue, ty: Ty, symbol: String) -> R<Func> {
        let takes = match glue {
            Glue::Start(_) | Glue::Taken(_) => 0,
            Glue::Drop | Glue::Clone | Glue::Hash => 1,
            Glue::DropRest | Glue::Equal | Glue::Order | Glue::Show | Glue::Say(_) => 2,
            Glue::Feed => 2,
            Glue::Json | Glue::Read => 2,
        };
        let mut params = self.word_locals(takes);
        self.ret = match glue {
            Glue::Drop | Glue::DropRest | Glue::Start(_) | Glue::Taken(_) => Ty::Unit,
            Glue::Clone => ty,
            Glue::Equal | Glue::Order | Glue::Hash | Glue::Show | Glue::Say(_) => Ty::I64,
            Glue::Json | Glue::Feed => Ty::I64,
            Glue::Read => Ty::with_args("option", &[ty]),
        };
        if self.layouts.width(self.ret)? > 1 {
            let at = self.word_local();
            params.push(at);
            self.ret_at = Some(at);
        }
        let param = |i: usize| Expr::Get(params[i]);
        match glue {
            Glue::Drop => self.drop_glue(ty, param(0))?,
            Glue::DropRest => self.drop_rest(ty, param(0), params[1])?,
            Glue::Clone => self.clone_glue(ty, param(0))?,
            Glue::Equal => self.equal_glue(ty, param(0), param(1))?,
            Glue::Order => self.order_glue(ty, param(0), param(1))?,
            Glue::Hash => self.hash_glue(ty, param(0))?,
            Glue::Feed => self.feed_glue(ty, params[0], param(1))?,
            Glue::Show => self.show_glue(ty, params[0], param(1))?,
            Glue::Json => self.json_glue(ty, params[0], param(1))?,
            Glue::Read => self.read_glue(ty, param(0), param(1))?,
            Glue::Start(f) => self.start_glue(ty, f)?,
            Glue::Say(inside) => self.say_glue(ty, inside, param(0), param(1))?,
            Glue::Taken(f) => return internal(format!("`{f}` is no glue")),
        }
        let title = symbol.clone();
        Ok(self.finish(symbol, title, params))
    }

    /// Runs `each` for the parts of a struct, or for those of the variant whose
    /// number is `tag`.
    pub(super) fn for_members(
        &mut self,
        ty: Ty,
        tag: &Expr,
        mut each: impl FnMut(&mut Self, usize, &[Part]) -> R<()>,
    ) -> R<()> {
        let shape = self.layouts.shape(ty)?;
        if !shape.is_enum {
            let parts: Vec<Part> = shape.members.iter().flatten().copied().collect();
            return each(self, 0, &parts);
        }
        for (i, parts) in shape.members.iter().enumerate() {
            let stmts = self.aside(|s| each(s, i, parts))?;
            if !stmts.is_empty() {
                let fits = Expr::bin(Bin::Eq, tag.clone(), Expr::Const(i as i64));
                self.out.push(Stmt::If(fits, stmts, Vec::new()));
            }
        }
        Ok(())
    }

    /// The number of the variant in a local, for an enum.
    pub(super) fn tag(&mut self, ty: Ty, place: &Place) -> R<Expr> {
        if self.layouts.shape(ty)?.is_enum {
            return Ok(self.steady(place.word(0)));
        }
        Ok(Expr::Const(0))
    }

    pub(super) fn return_word(&mut self, value: Expr) {
        self.out.push(Stmt::Return(Some(value)));
    }

    fn drop_glue(&mut self, ty: Ty, value: Expr) -> R<()> {
        if let Ty::Dyn(..) = ty {
            return self.drop_object(ty, value);
        }
        if let Ty::Vec(e) = ty {
            let stmts = self.aside(|s| {
                s.for_elements(value.clone(), *e, |s, at| s.drop_value(&Place::at(at), *e))?;
                let free = s.runtime("__drop_list", vec![value.clone()]);
                s.out.push(Stmt::Do(free));
                Ok(())
            })?;
            self.out.push(Stmt::If(value, stmts, Vec::new()));
            return Ok(());
        }
        if let Some((end, _)) = end_and_copy(ty) {
            let end = self.runtime(end, vec![value.clone()]);
            self.out.push(Stmt::Do(end));
        }
        let mut place = self.lent(value, ty)?;
        let alive = self.layouts.shape(ty)?.alive;
        if let (Some((full, args)), Some(alive)) = (self.types.destructor(ty), alive) {
            if let Place::Words(words) = place {
                place = self.boxed(words)?;
            }
            let symbol = self.symbol_of(full, args);
            let call = Expr::call(&symbol, vec![place.address()?]);
            let is_alive = place.word(alive);
            self.out
                .push(Stmt::If(is_alive, vec![Stmt::Do(call)], Vec::new()));
        }
        let tag = self.tag(ty, &place)?;
        self.for_members(ty, &tag, |s, _, parts| {
            for (i, p) in parts.iter().enumerate() {
                match ty {
                    // Its first list goes the other way round.
                    Ty::Named("deque", [elem]) if i == 0 && s.layouts.is_owned(*elem) => {
                        s.drop_backwards(place.word(p.at), *elem)?;
                    }
                    _ => s.drop_part(&place, p)?,
                }
            }
            Ok(())
        })
    }

    /// Frees a list from its last element to the first: the first list of a `deque` goes the
    /// other way round.
    fn drop_backwards(&mut self, list: Expr, elem: Ty) -> R<()> {
        let step = 8 * self.layouts.stride(elem)? as i64;
        let list = self.steady(list);
        let at = self.word_local();
        let stmts = self.aside(|s| {
            let bytes = Expr::bin(Bin::Mul, list.clone().len(), Expr::Const(step));
            s.set(at, Expr::bin(Bin::Add, add(list.clone(), 8), bytes));
            let body = s.aside(|s| {
                s.set(at, add(Expr::Get(at), -step));
                s.drop_value(&Place::at(Expr::Get(at)), elem)
            })?;
            s.out.push(Stmt::Loop {
                cond: Expr::bin(Bin::Ne, Expr::Get(at), add(list.clone(), 8)),
                body,
                next: Vec::new(),
            });
            let free = s.runtime("__drop_list", vec![list.clone()]);
            s.out.push(Stmt::Do(free));
            Ok(())
        })?;
        self.out.push(Stmt::If(list, stmts, Vec::new()));
        Ok(())
    }

    /// Frees the elements from the address in `at` on, and the list.
    fn drop_rest(&mut self, ty: Ty, list: Expr, at: Local) -> R<()> {
        let elem = ty.element().unwrap_or(Ty::I64);
        let step = 8 * self.layouts.stride(elem)? as i64;
        let bytes = Expr::bin(Bin::Mul, list.clone().len(), Expr::Const(step));
        let mut end = Expr::bin(Bin::Add, add(list.clone(), 8), bytes);
        self.hold(&mut end);
        let body = self.aside(|s| s.drop_value(&Place::at(Expr::Get(at)), elem))?;
        self.out.push(Stmt::Loop {
            cond: Expr::bin(Bin::Ne, Expr::Get(at), end),
            body,
            next: vec![Stmt::Set(at, add(Expr::Get(at), step))],
        });
        let free = self.runtime("__drop_list", vec![list]);
        self.out.push(Stmt::Do(free));
        Ok(())
    }

    fn clone_glue(&mut self, ty: Ty, value: Expr) -> R<()> {
        // Whoever needs this was told to make a copy.
        self.is_told = true;
        // `impl Clone for Box<dyn Shape>`
        let of_object = match ty {
            Ty::Dyn(..) => self.types.function_for(ty, "clone", &[]),
            _ => None,
        };
        if let Some((full, args)) = self.types.copier(ty).or(of_object) {
            let symbol = self.symbol_of(full, args);
            let words = self.result_of(Callee::Fn(symbol), vec![value], ty)?;
            return self.give(words);
        }
        if let Ty::Dyn(..) = ty {
            return self.clone_object(ty, value);
        }
        if let Ty::Vec(e) = ty {
            // A list of its own always has room for something, see `heap.gft`.
            let empty = Expr::bin(Bin::Eq, value.clone().len(), Expr::Const(0));
            let nothing = vec![Stmt::Return(Some(Expr::Text(String::new())))];
            self.out.push(Stmt::If(empty, nothing, Vec::new()));
            let step = 8 * self.layouts.stride(*e)? as i64;
            let size = vec![value.clone().len(), Expr::Const(step)];
            let mut made = self.runtime("__new_list", size);
            self.hold(&mut made);
            let to = self.word_local();
            self.set(to, add(made.clone(), 8));
            self.for_elements(value.clone(), *e, |s, at| {
                let copy = s.clone_of(*e, Place::at(at))?;
                s.write(Place::at(Expr::Get(to)), copy)?;
                s.out.push(Stmt::Set(to, add(Expr::Get(to), step)));
                Ok(())
            })?;
            self.out.push(Stmt::Poke {
                at: made.clone(),
                offset: 0,
                value: value.len(),
            });
            self.return_word(made);
            return Ok(());
        }
        if let Some((_, copy)) = end_and_copy(ty) {
            let symbol = self.symbol_of(copy, &[]);
            let words = self.result_of(Callee::Fn(symbol), vec![value], ty)?;
            return self.give(words);
        }
        let place = self.lent(value, ty)?;
        let tag = self.tag(ty, &place)?;
        let shape = self.layouts.shape(ty)?;
        let is_enum = shape.is_enum;
        self.for_members(ty, &tag, |s, i, parts| {
            if is_enum && !parts.iter().any(|p| p.in_cell || s.layouts.is_owned(p.ty)) {
                return Ok(());
            }
            let mut words = shape.nothing();
            if is_enum {
                words[0] = Expr::Const(i as i64);
            }
            for p in parts {
                let from = s.part(&place, p);
                let mut copy = s.after(&mut words, |s| s.clone_of(p.ty, from))?;
                if p.in_cell {
                    copy = vec![s.after(&mut words, |s| s.cell(copy))?];
                }
                for (k, w) in copy.into_iter().enumerate() {
                    words[p.at + k] = w;
                }
            }
            s.give(words)
        })?;
        if is_enum {
            let words = self.read(place, ty)?;
            self.give(words)?;
        }
        Ok(())
    }

    fn equal_glue(&mut self, ty: Ty, a: Expr, b: Expr) -> R<()> {
        if let Ty::Vec(e) = ty {
            let lengths = Expr::bin(Bin::Ne, a.clone().len(), b.clone().len());
            self.refuse(lengths, 0);
            let step = 8 * self.layouts.stride(*e)? as i64;
            let other = self.word_local();
            self.set(other, add(b, 8));
            self.for_elements(a, *e, |s, at| {
                let same = s.equal_at(*e, Place::at(at), Place::at(Expr::Get(other)))?;
                s.refuse(same.negated(), 0);
                s.out.push(Stmt::Set(other, add(Expr::Get(other), step)));
                Ok(())
            })?;
            self.return_word(Expr::Const(1));
            return Ok(());
        }
        let (a, b) = (self.lent(a, ty)?, self.lent(b, ty)?);
        let tag = self.tag(ty, &a)?;
        if self.layouts.shape(ty)?.is_enum {
            self.refuse(Expr::bin(Bin::Ne, tag.clone(), b.word(0)), 0);
        }
        self.for_members(ty, &tag, |s, _, parts| {
            for p in parts {
                let (x, y) = (s.part(&a, p), s.part(&b, p));
                let same = s.equal_at(p.ty, x, y)?;
                if same != Expr::Const(1) {
                    s.refuse(same.negated(), 0);
                }
            }
            Ok(())
        })?;
        self.return_word(Expr::Const(1));
        Ok(())
    }

    /// Returns `answer` when `cond` holds.
    fn refuse(&mut self, cond: Expr, answer: i64) {
        let stmts = vec![Stmt::Return(Some(Expr::Const(answer)))];
        self.out.push(Stmt::If(cond, stmts, Vec::new()));
    }

    fn equal_at(&mut self, ty: Ty, a: Place, b: Place) -> R<Expr> {
        let (a, b) = (self.borrowed(a, ty)?, self.borrowed(b, ty)?);
        self.equal(ty, a, b)
    }

    /// Returns the order of two values unless they are equal.
    fn decide(&mut self, ty: Ty, a: Place, b: Place) -> R<()> {
        let (a, b) = (self.borrowed(a, ty)?, self.borrowed(b, ty)?);
        let mut order = self.order(ty, a, b)?;
        if order != Expr::Const(0) {
            self.hold(&mut order);
            let stmts = vec![Stmt::Return(Some(order.clone()))];
            self.out.push(Stmt::If(order, stmts, Vec::new()));
        }
        Ok(())
    }

    fn order_glue(&mut self, ty: Ty, a: Expr, b: Expr) -> R<()> {
        if let Ty::Vec(e) = ty {
            let step = 8 * self.layouts.stride(*e)? as i64;
            let bytes = Expr::bin(Bin::Mul, b.clone().len(), Expr::Const(step));
            let mut end = Expr::bin(Bin::Add, add(b.clone(), 8), bytes);
            self.hold(&mut end);
            let other = self.word_local();
            self.set(other, add(b.clone(), 8));
            self.for_elements(a.clone(), *e, |s, at| {
                s.refuse(Expr::bin(Bin::Eq, Expr::Get(other), end), 1);
                s.decide(*e, Place::at(at), Place::at(Expr::Get(other)))?;
                s.out.push(Stmt::Set(other, add(Expr::Get(other), step)));
                Ok(())
            })?;
            let order = self.sign(Bin::Lt, Bin::Gt, a.len(), b.len());
            self.return_word(order);
            return Ok(());
        }
        let (a, b) = (self.lent(a, ty)?, self.lent(b, ty)?);
        let tag = self.tag(ty, &a)?;
        if self.layouts.shape(ty)?.is_enum {
            self.decide(Ty::I64, Place::Words(vec![tag.clone()]), b.part(0, 1))?;
        }
        // Of a map only the entries count, not the table that finds them.
        let count = match ty {
            Ty::Named("map", _) => 2,
            _ => usize::MAX,
        };
        self.for_members(ty, &tag, |s, _, parts| {
            for p in parts.iter().take(count) {
                let (x, y) = (s.part(&a, p), s.part(&b, p));
                s.decide(p.ty, x, y)?;
            }
            Ok(())
        })?;
        self.return_word(Expr::Const(0));
        Ok(())
    }

    fn hash_glue(&mut self, ty: Ty, value: Expr) -> R<()> {
        let sum = self.word_local();
        let mix = |s: &mut Self, ty: Ty, at: Place| -> R<()> {
            let word = s.borrowed(at, ty)?;
            let hash = s.hash(ty, word)?;
            let mixed = s.runtime("__mix", vec![Expr::Get(sum), hash]);
            s.set(sum, mixed);
            Ok(())
        };
        if let Ty::Vec(e) = ty {
            self.set(sum, value.clone().len());
            self.for_elements(value, *e, |s, at| mix(s, *e, Place::at(at)))?;
        } else {
            let place = self.lent(value, ty)?;
            let tag = self.tag(ty, &place)?;
            self.set(sum, tag.clone());
            self.for_members(ty, &tag, |s, _, parts| {
                for p in parts {
                    let at = s.part(&place, p);
                    mix(s, p.ty, at)?;
                }
                Ok(())
            })?;
        }
        self.return_word(Expr::Get(sum));
        Ok(())
    }

    /// Runs `f`, which returns a `result<unit, E>`, and ends the program with its
    /// error.
    fn start_glue(&mut self, error: Ty, f: &'static str) -> R<()> {
        // The function says it by the full name of the type, which the program need not write.
        let gives = self.types.fn_types(f).map(|(_, ret)| ret);
        let result = gives.unwrap_or_else(|| Ty::with_args("result", &[Ty::Unit, error]));
        let words = self.result_of(Callee::Fn(f.to_string()), Vec::new(), result)?;
        let shape = self.layouts.shape(result)?;
        let mut words = words;
        self.hold_all(&mut words);
        let place = Place::Words(words);
        let failed = place.word(0);
        let stmts = self.aside(|s| {
            let mut out = Expr::Text("Error: ".to_string());
            if let Some(p) = shape.members[1].first() {
                let word = s.borrowed(place.part(p.at, p.width), p.ty)?;
                out = s.shown(out, p.ty, word, true)?;
            }
            let call = s.runtime("__fail", vec![out]);
            s.out.push(Stmt::Do(call));
            Ok(())
        })?;
        self.out.push(Stmt::If(failed, stmts, Vec::new()));
        Ok(())
    }

    /// The function that writes values of a type.
    pub(super) fn show_symbol(&mut self, ty: Ty) -> String {
        self.need(Instance::Glue(Glue::Show, looked_at(ty)))
    }
}
