//! Patterns for the elements of a list: `[]`, `["add", x, y]`, `[first, .., last]`.

use super::values::Place;
use super::{add, internal, Lowerer, R};
use crate::ast::{Kind, Node, REST};
use crate::ir::{Bin, Expr};
use crate::types::Ty;

/// Where an element lies that a pattern is for: so many after the start, or before the end.
#[derive(Clone, Copy)]
enum At {
    Start(usize),
    End(usize),
}

/// The pattern for the rest of a list, with the number of elements before and after it.
type Rest<'n> = (&'n Node, usize, usize);

/// The patterns for single elements with their places, and the one for the rest if there is one.
fn placed(p: &Node) -> (Vec<(&Node, At)>, Option<Rest<'_>>) {
    let rest = p
        .kids
        .iter()
        .position(|k| k.kind == Kind::Pattern && k.val == REST);
    let count = p.kids.len();
    let place = |(i, k)| match rest {
        Some(at) if i == at => None,
        Some(at) if i > at => Some((k, At::End(count - i))),
        _ => Some((k, At::Start(i))),
    };
    let single = p.kids.iter().enumerate().filter_map(place).collect();
    (single, rest.map(|at| (&p.kids[at], at, count - at - 1)))
}

impl<'a> Lowerer<'a> {
    /// The place of an element of `list`, the address of a list with elements of this size.
    fn element_at(list: &Expr, at: At, stride: usize) -> Place {
        match at {
            At::Start(i) => Place::at(list.clone()).part(1 + i * stride, stride),
            At::End(i) => {
                let step = Expr::Const(8 * stride as i64);
                let whole = Expr::bin(Bin::Mul, list.clone().load(0), step);
                let end = Expr::bin(Bin::Add, list.clone(), whole);
                Place::at(add(end, 8 - 8 * (i * stride) as i64)).part(0, stride)
            }
        }
    }

    /// Whether the list at the address `list` has as many elements as the pattern asks for, and
    /// they fit. Elements are read only when there are enough.
    pub(super) fn elements_fit(&mut self, p: &'a Node, ty: Ty, list: &Expr) -> R<Expr> {
        let Some(elem) = ty.element() else {
            return internal("a pattern for a list, and no list");
        };
        let (single, rest) = placed(p);
        let count = Expr::Const(single.len() as i64);
        let how = if rest.is_some() { Bin::Ge } else { Bin::Eq };
        let mut all = Expr::bin(how, list.clone().load(0), count);
        let stride = self.layouts.stride(elem)?;
        for (k, at) in single {
            let place = Self::element_at(list, at, stride);
            let key = match self.layouts.width(elem)? {
                0 => Expr::Const(0),
                _ => place.word(0),
            };
            if let Some(fits) = self.fits(k, &place, elem, &key)? {
                all = Expr::All(Box::new(all), Box::new(fits));
            }
        }
        Ok(all)
    }

    /// Gives names to elements of a list that stays where it is.
    pub(super) fn bind_elements(&mut self, p: &'a Node, place: &Place, ty: Ty) -> R<()> {
        let Some(elem) = ty.element() else {
            return internal("a pattern for a list, and no list");
        };
        let list = self.steady(place.word(0));
        let (single, rest) = placed(p);
        let stride = self.layouts.stride(elem)?;
        for (k, at) in single {
            self.bind_seen(k, &Self::element_at(&list, at, stride), elem)?;
        }
        let Some((rest, before, after)) = rest else {
            return Ok(());
        };
        match rest.kids.first() {
            Some(name) if name.val != "_" => {
                let ends = [before, after].map(|n| Expr::Const(n as i64));
                let words = std::iter::once(list).chain(ends).collect();
                let types = Ty::leak_all(&[elem]);
                let part = self.library("__between", types, words);
                self.declare_all(&name.val, Ty::Vec(elem.leak()), vec![part])
            }
            _ => Ok(()),
        }
    }
}
