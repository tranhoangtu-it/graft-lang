//! Variables that get a value by `let`, a loop or a pattern, one or the parts of a tuple,
//! and assignments to several places at once.

use crate::ast::{Kind, Node};
use crate::names;
use crate::types::Ty;

use super::context::{Cx, Var};
use super::places::Looked;
use super::Checker;

/// What is the same for all variables declared by one node.
#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    /// `let mut`
    pub(super) mutable: bool,
    /// The `let`.
    pub(super) decl: Option<&'a Node>,
    /// What they are borrowed from.
    pub(super) lender: Option<&'a Node>,
}

impl Checker<'_> {
    /// Declares the variables `text` names, for a value of type `ty` or a look at one. `n`
    /// is the node to blame.
    pub(super) fn bind<'a>(
        &mut self,
        text: &'a str,
        ty: Option<Ty>,
        n: &Node,
        source: Source<'a>,
        cx: &mut Cx<'a>,
    ) {
        let Some(parts) = names::parts(text) else {
            let (name, is_mut) = names::variable(text);
            cx.declare(Var {
                name,
                // What is not named is not looked into.
                ty: ty.filter(|_| name != "_"),
                mutable: source.mutable || is_mut,
                decl: source.decl,
                lender: source.lender,
                of: None,
                taker: None,
            });
            return;
        };
        let types = ty.and_then(|t| match names::is_list(text) {
            true => self.element_of(t, n, cx).map(|e| vec![e; parts.len()]),
            false => self.parts_of(t, parts.len(), n, cx),
        });
        for (i, part) in parts.into_iter().enumerate() {
            let ty = types.as_ref().map(|t| t[i]);
            self.bind(part, ty, n, source, cx);
        }
    }

    /// The type of the elements of a list, seen as the list is.
    fn element_of(&mut self, ty: Ty, n: &Node, cx: &mut Cx<'_>) -> Option<Ty> {
        let ty = cx.resolve(ty);
        if let Ty::Infer(_) = ty {
            let element = cx.fresh();
            cx.unify(ty, Ty::Vec(element.leak()));
            return Some(element);
        }
        let Some(element) = ty.target().element() else {
            let msg = format!(
                "this gives names to the elements of a list, but the value is a `{}`",
                ty.name()
            );
            self.error(cx, "E0703", n, msg, None);
            return None;
        };
        Some(match ty {
            Ty::Ref(_, true) if element != Ty::Unit => Ty::Ref(element.leak(), true),
            Ty::Ref(..) if self.sigs.is_owned(element) => Ty::Ref(element.leak(), false),
            _ => element,
        })
    }

    /// The types of the values of a tuple of `count` values, each seen as the whole is.
    fn parts_of(&mut self, ty: Ty, count: usize, n: &Node, cx: &mut Cx<'_>) -> Option<Vec<Ty>> {
        let ty = cx.resolve(ty);
        if let Ty::Infer(_) = ty {
            let parts: Vec<Ty> = (0..count).map(|_| cx.fresh()).collect();
            cx.unify(ty, Ty::tuple(&parts)?);
            return Some(parts);
        }
        let Some(parts) = ty.target().tuple_parts().filter(|p| p.len() == count) else {
            let msg = match ty.target().tuple_parts() {
                Some(parts) => format!(
                    "there are {count} names for the {} values of a `{}`; `_` stands for one that is not needed",
                    parts.len(),
                    ty.target().name()
                ),
                None => format!("this takes a tuple apart, but the value is a `{}`", ty.name()),
            };
            self.error(cx, "E0703", n, msg, None);
            return None;
        };
        let seen = |part: &Ty| match ty {
            Ty::Ref(_, true) if *part != Ty::Unit => Ty::Ref(part.leak(), true),
            Ty::Ref(_, false) if self.sigs.is_owned(*part) => Ty::Ref(part.leak(), false),
            _ => *part,
        };
        Some(parts.iter().map(seen).collect())
    }

    /// `(a, v[i]) = value;`: the value comes first, then one place after the other.
    pub(super) fn assign_tuple<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        let last = s.kids.len() - 1;
        let start = cx.mark();
        let places: Vec<Option<Looked>> = (0..last)
            .map(|i| self.child(s, i, cx, |c, t, cx| c.assigned(t, cx)))
            .collect();
        let mark = cx.mark();
        let types: Vec<Ty> = places
            .iter()
            .map(|p| match p {
                Some(p) => cx.resolve(p.ty),
                None => cx.fresh(),
            })
            .collect();
        let Some(want) = Ty::tuple(&types) else {
            return;
        };
        let got = self.child(s, last, cx, |c, v, cx| {
            c.expect(v, want, "assigned value", cx)
        });
        cx.note(s, want);
        self.places_kept(s, start..mark, cx);
        if got.is_none() {
            return;
        }
        for (i, place) in places.iter().enumerate() {
            let Some(place) = place else {
                continue;
            };
            self.child(s, i, cx, |c, t, cx| match t.kind {
                Kind::Var => c.renew(t, place, cx),
                _ => c.change(t, t, place, cx),
            });
        }
    }

    /// A place on the left side of an assignment.
    fn assigned<'a>(&mut self, t: &'a Node, cx: &mut Cx<'a>) -> Option<Looked> {
        let looked = match t.kind {
            Kind::Var => {
                let looked = self.named(t, true, cx)?;
                cx.note(t, looked.ty);
                looked
            }
            // The note on what `index_mut` gives says that it is a place.
            _ => self.look(t, None, cx)?,
        };
        let var = looked
            .var()
            .filter(|v| t.kind == Kind::Var && cx.cursors.contains(v));
        if var.is_some_and(|v| matches!(cx.vars[v].ty, Some(Ty::Ref(_, true)))) {
            let msg = format!(
                "`{0}` stands for a place; give it another one in a statement of its own, `{0} = &mut place;`, or change what is there with `*{0} = value;`",
                t.val
            );
            self.error(cx, "E0403", t, msg, None);
            return None;
        }
        if let Ty::Arr(..) | Ty::Slice(..) = cx.resolve(looked.ty) {
            let msg = "cannot assign a whole array; assign its elements one by one".to_string();
            self.error(cx, "E0402", t, msg, None);
            return None;
        }
        Some(looked)
    }
}
