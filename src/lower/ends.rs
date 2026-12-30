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
use crate::ast::{Kind, Node};
use crate::ir::{Expr, Stmt};
use crate::names;
use crate::types::Ty;

/// The value that a block ends in while it is worked out: where the variables of the block
/// start, what was made for the value, and the names of the arms if it is a `match`.
pub(super) struct Ending {
    mark: usize,
    made: usize,
    names: usize,
}

impl<'a> Lowerer<'a> {
    /// Whether the value of type `part` that starts at word `at` of a value of type `whole`
    /// lies in something with a function `drop`. Then it stays there for that function, and
    /// who wants it gets a copy. None when no such part is found.
    pub(super) fn lies_in_ended(&self, whole: Ty, at: usize, part: Ty) -> R<Option<bool>> {
        if at == 0 && whole == part {
            return Ok(Some(false));
        }
        let Ty::Named(name, _) = whole else {
            return Ok(None);
        };
        if self.types.type_def(name).is_none() {
            return Ok(None);
        }
        let shape = self.layouts.shape(whole)?;
        for p in shape.members.iter().flatten() {
            if p.in_cell || !(p.at..p.at + p.width).contains(&at) {
                continue;
            }
            if let Some(inside) = self.lies_in_ended(p.ty, at - p.at, part)? {
                return Ok(Some(inside || self.types.destructor(whole).is_some()));
            }
        }
        Ok(None)
    }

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
            let owner = spot.owner.map(|(var, first)| (var, first + part.at));
            if part.in_cell && !self.leaves_some(k, part.ty)? {
                // A heap cell that is emptied as a whole is nobody's any more.
                let cell = self.steady(spot.place.word(part.at));
                self.take_apart(k, &Place::at(cell.clone()), part.ty)?;
                let free = self.runtime("__free", vec![cell]);
                self.out.push(Stmt::Do(free));
                match owner {
                    Some((var, at)) => self.moved(var, at, 1),
                    None => self.write(spot.place.part(part.at, 1), vec![Expr::Const(0)])?,
                }
                continue;
            }
            let place = self.part(&spot.place, &part);
            let inner = Spot {
                place: self.steady_place(place),
                ty: part.ty,
                owner: owner.filter(|_| !part.in_cell),
            };
            self.take_named(k, &inner)?;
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
                _ => false,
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

    /// The value that a block ends in begins here; the variables of the block start at `mark`.
    /// What is made for the value on the way goes away after these, as in Rust.
    pub(super) fn begin_ending(&mut self, mark: usize) {
        self.endings.push(Ending {
            mark,
            made: self.vars.len(),
            names: usize::MAX,
        });
    }

    /// What the `match` that a block ends in is about is there. The names of its arms follow.
    pub(super) fn names_begin(&mut self) {
        let names = self.vars.len();
        if let Some(ending) = self.endings.last_mut() {
            ending.names = names;
        }
    }

    /// The variables from `mark` on in the order in which they go away.
    pub(super) fn in_order_of_ends(&self, mark: usize) -> Vec<usize> {
        let mut order = Vec::new();
        let mut end = self.vars.len();
        for e in self.endings.iter().rev().take_while(|e| e.mark >= mark) {
            let [names, made] = [e.names, e.made].map(|at| at.min(end));
            order.extend((names..end).rev());
            // A part of a list that is lent ends before the list does.
            let is_part = |v: &usize| self.vars[*v].is_part;
            order.extend((made..names).rev().filter(is_part));
            order.extend((e.mark..made).rev());
            order.extend((made..names).rev().filter(|v| !is_part(v)));
            end = e.mark;
        }
        order.extend((mark..end).rev());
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
            let inner = Spot {
                place: self.steady_place(place),
                ty: part.ty,
                owner: spot
                    .owner
                    .filter(|_| !part.in_cell)
                    .map(|(var, first)| (var, first + part.at)),
            };
            self.let_named(text, inner)?;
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
