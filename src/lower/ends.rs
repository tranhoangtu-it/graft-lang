//! Where the parts of a value go away that a pattern has no name for, and what stays whole
//! because a function `drop` still has to see it.
//!
//! `_` and `..` take nothing: what they stand for stays where it was. In a variable that is
//! until the scope of the variable ends, in a value made on the spot until the statement
//! is over, and in what a loop or a lambda was given until the round or the call is over.
//! Where nobody can see when something goes away it is freed at once.

use super::exprs::Spot;
use super::values::Place;
use super::{Lowerer, R};
use crate::ast::{is_value, Kind, Node, LAST};
use crate::ir::{Expr, Stmt};
use crate::names;
use crate::types::Ty;

impl<'a> Lowerer<'a> {
    /// Takes out of a place what the pattern has names for. The rest stays in it.
    pub(super) fn take_named(&mut self, p: &'a Node, spot: &Spot) -> R<()> {
        let is_name = matches!(p.kind, Kind::Bind | Kind::Pattern) && p.kids.is_empty();
        if is_name && self.target(p).is_none() {
            return self.let_named(&p.val, spot.clone());
        }
        if p.kind != Kind::Pattern || p.kids.is_empty() {
            return Ok(());
        }
        for (k, part) in self.inside(p, spot.ty)? {
            let place = self.part(&spot.place, &part);
            let inner = spot.part(place, &part, self.types);
            if part.in_cell && !inner.held && !self.leaves_some(k, part.ty)? {
                // A heap cell that is emptied as a whole is nobody's any more.
                let cell = self.steady(spot.place.word(part.at));
                self.take_apart(k, &Place::at(cell.clone()), part.ty)?;
                let free = self.runtime("__free", vec![cell]);
                self.out.push(Stmt::Do(free));
                match spot.owner {
                    Some((var, first)) => self.moved(var, first + part.at, 1),
                    None => self.write(spot.place.part(part.at, 1), vec![Expr::Const(0)])?,
                }
                continue;
            }
            let place = self.steady_place(inner.place);
            self.take_named(k, &Spot { place, ..inner })?;
        }
        Ok(())
    }

    /// Whether this last statement of a block is the value the block has. That of a function
    /// is a `return` in the tree, and a `match` has them at the end of its arms.
    pub(super) fn gives_back(&self, last: &Node) -> bool {
        self.types.has_destructors()
            && match last.kind {
                Kind::Match => true,
                Kind::Return => self.lasts.iter().any(|s| std::ptr::eq(*s, last)),
                Kind::ExprStmt => last.val == LAST,
                // In a lambda that gives nothing.
                _ => is_value(last),
            }
    }

    /// Finds the values that the body of a function ends in.
    pub(super) fn find_lasts(&mut self, block: &'a Node) {
        let Some(last) = block.kids.last() else {
            return;
        };
        match last.kind {
            Kind::Return => self.lasts.push(last),
            Kind::If => last.kids[1..].iter().for_each(|b| match b.kind {
                Kind::Block => self.find_lasts(b),
                _ => b.kids[1..].iter().for_each(|b| self.find_lasts(b)),
            }),
            Kind::Match => {
                let arms = last.kids[1..].iter();
                arms.filter_map(|arm| arm.kids.last())
                    .for_each(|b| self.find_lasts(b));
            }
            _ => {}
        }
    }

    /// The variables from `mark` on in the order in which they go away: the last one first, and
    /// in each statement what was only made to be looked at after all else. In a block that is
    /// so with the value it ends in, which belongs to the statement around it. What is there of
    /// a value that is half made goes before what it was made with.
    pub(super) fn in_order_of_ends(&self, mark: usize) -> Vec<usize> {
        let mut order = Vec::new();
        let mut end = self.vars.len();
        for frame in self.frames.iter().rev().chain([&mark]) {
            let start = mark.max(*frame);
            // A part of a list that is lent ends before the list does.
            let is_looked_at = |v: &usize| {
                let v = &self.vars[*v];
                v.name.is_empty() && !v.is_half && !v.is_part
            };
            order.extend((start..end).rev().filter(|v| !is_looked_at(v)));
            order.extend((start..end).rev().filter(is_looked_at));
            end = end.min(start);
        }
        // The parts of a parameter that have names go away with it.
        let of = |v: usize| self.vars[v].of_param.filter(|p| *p >= mark);
        if !order.iter().any(|v| of(*v).is_some()) {
            return order;
        }
        let parts = |p: usize| order.iter().copied().filter(move |v| of(*v) == Some(p));
        let whole = order.iter().filter(|v| of(**v).is_none());
        whole.flat_map(|v| parts(*v).chain([*v])).collect()
    }

    /// Takes the parameters apart that are written as a pattern, and gives the number of
    /// statements the parser made of that.
    pub(super) fn take_parameters_apart(&mut self, body: &'a Node) -> R<usize> {
        let params = self.vars.len();
        let is_one = |s: &&Node| {
            let init = s.kids.get(1).filter(|_| s.kind == Kind::LetTuple);
            init.is_some_and(|init| {
                let names: Vec<&str> = names::all(&s.val).collect();
                init.kind == Kind::Var && init.val == names.join("_")
            })
        };
        let count = body.kids.iter().take_while(is_one).count();
        for s in &body.kids[..count] {
            let of = self.find(&s.kids[1].val).filter(|v| *v < params);
            let first = self.vars.len();
            self.stmt(s)?;
            for v in &mut self.vars[first..] {
                v.of_param = of;
            }
        }
        Ok(count)
    }
    /// Whether what an arm with a condition has names for goes away with the arm, and that
    /// shows. `value` is what the `match` is about, and it is at `spot`.
    pub(super) fn goes_with_arm(&self, value: &Node, spot: &Spot) -> bool {
        value.kind != Kind::Ref && spot.owner.is_some() && self.types.shows_end(spot.ty)
    }

    /// Whether a pattern leaves something in a value of this type.
    fn leaves_some(&self, p: &'a Node, ty: Ty) -> R<bool> {
        if !self.layouts.is_owned(ty) {
            return Ok(false);
        }
        if p.kind != Kind::Pattern || p.kids.is_empty() {
            let is_name = matches!(p.kind, Kind::Bind | Kind::Pattern) && self.target(p).is_none();
            return Ok(!is_name || names::all(&p.val).any(|name| name == "_"));
        }
        let inside = self.inside(p, ty)?;
        if !self.unnamed(p, ty, &inside)?.is_empty() {
            return Ok(true);
        }
        for (k, part) in inside {
            if self.leaves_some(k, part.ty)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `let (a, _) = pair;` for a place: the same for names that are written as a text.
    pub(super) fn let_named(&mut self, text: &'a str, spot: Spot) -> R<()> {
        let parts = names::parts(text).filter(|_| !names::is_list(text));
        let Some(parts) = parts else {
            if names::variable(text).0 == "_" {
                return Ok(());
            }
            let ty = spot.ty;
            let mut values = self.take(spot)?;
            self.hold_all(&mut values);
            return self.declare_given(text, ty, values);
        };
        let shape = self.layouts.shape(spot.ty)?;
        for (text, member) in parts.into_iter().zip(&shape.members) {
            let part = member[0];
            let place = self.part(&spot.place, &part);
            let place = self.steady_place(place);
            self.let_named(text, spot.part(place, &part, self.types))?;
        }
        Ok(())
    }

    /// Declares the variables `text` names for what a loop or a lambda was given. What has
    /// no name lives as long as they do and goes away after them.
    pub(super) fn declare_given(&mut self, text: &'a str, ty: Ty, mut values: Vec<Expr>) -> R<()> {
        if !names::all(text).any(|n| n == "_") || !self.types.shows_end(ty) {
            return self.declare_all(text, ty, values);
        }
        self.hold_all(&mut values);
        self.declare_some(text, ty, &values, false)?;
        self.declare_some(text, ty, &values, true)
    }

    /// Declares either the variables with a name or, without one, the parts that have none.
    fn declare_some(&mut self, text: &'a str, ty: Ty, values: &[Expr], named: bool) -> R<()> {
        if names::is_list(text) {
            return match named {
                true => self.declare_elements(text, ty, &mut values.to_vec(), true),
                false => Ok(()),
            };
        }
        let Some(parts) = names::parts(text) else {
            return match (names::variable(text).0 != "_", named) {
                (true, true) => self.declare_all(text, ty, values.to_vec()),
                (false, false) => self.kept(values.to_vec(), ty).map(|_| ()),
                _ => Ok(()),
            };
        };
        let shape = self.layouts.shape(ty)?;
        for (text, member) in parts.into_iter().zip(&shape.members) {
            let part = &member[0];
            let own = &values[part.at..part.at + part.width];
            self.declare_some(text, part.ty, own, named)?;
        }
        Ok(())
    }
}
