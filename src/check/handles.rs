//! Values that lead to something others may know as well: an `arc`, or a lock that is held.
//! Where the value behind one is called for, the handle stands for that, as a borrowed
//! variable stands for what it borrows. `*handle` says so where nothing else does.

use crate::ast::{Kind, Node};
use crate::defs::LIBRARY;
use crate::types::Ty;

use super::context::Cx;
use super::places::{Looked, Movable, Spot, Writable};
use super::Checker;

/// The note on a `*x` whose value is a copy of what is there.
pub(crate) const COPIED: &str = "clone";

impl Checker<'_> {
    /// What is behind something that was looked at, one step further.
    fn step<'a>(looked: &Looked, cx: &Cx<'a>) -> Option<Looked> {
        let (inner, can_change) = cx.resolve(looked.ty).behind()?;
        let writable = match can_change {
            true => Writable::Yes,
            false => Writable::Behind,
        };
        let spot = match &looked.spot {
            Some(spot) => Spot {
                writable,
                movable: Movable::Borrowed,
                ..spot.clone()
            },
            None => Spot {
                var: None,
                path: String::new(),
                writable,
                movable: Movable::Borrowed,
            },
        };
        Some(Looked {
            ty: inner,
            spot: Some(spot),
        })
    }

    /// Notes that `n` stands for what is behind it, as far as `looked` says.
    fn note_behind<'a>(n: &'a Node, handle: Ty, looked: &Looked, cx: &mut Cx<'a>) {
        let (handle, value) = (cx.resolve(handle), cx.resolve(looked.ty));
        let mut n = n;
        loop {
            // The place under a `&` or a `*` is what says it.
            let is_mark = n.kind == Kind::Ref || n.kind == Kind::Unary && n.val == "*";
            if !is_mark {
                break;
            }
            cx.note(n, value);
            n = &n.kids[0];
        }
        // A function that gives a place gives the one of the handle: `o.as_ref().unwrap()`.
        let gives = matches!(n.kind, Kind::Call | Kind::Try);
        let handle = match n.ty.get().filter(|_| gives) {
            Some(Ty::Ref(of, mutable)) if cx.resolve(*of) == handle => {
                Ty::Ref(handle.leak(), mutable)
            }
            _ => handle,
        };
        n.ty.set_behind(handle, value);
        if handle.is_open() || value.is_open() {
            cx.open.push(n);
        }
    }

    /// The value behind everything that only leads to one.
    pub(super) fn through<'a>(&self, n: &'a Node, looked: Looked, cx: &mut Cx<'a>) -> Looked {
        self.through_until(n, looked, cx, |_| false)
    }

    /// The same up to a type for which `fits` holds.
    pub(super) fn through_until<'a>(
        &self,
        n: &'a Node,
        looked: Looked,
        cx: &mut Cx<'a>,
        fits: impl Fn(Ty) -> bool,
    ) -> Looked {
        let handle = looked.ty;
        let mut looked = looked;
        let mut is_changed = false;
        while !fits(cx.resolve(looked.ty)) {
            let Some(next) = Self::step(&looked, cx) else {
                break;
            };
            looked = next;
            is_changed = true;
        }
        if is_changed {
            Self::note_behind(n, handle, &looked, cx);
        }
        looked
    }

    /// The value of the type its place calls for, which may be behind it.
    pub(super) fn as_wanted<'a>(
        &self,
        n: &'a Node,
        looked: Looked,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Looked {
        if cx.resolve(looked.ty).behind().is_none() {
            return looked;
        }
        // What is not known can be the handle itself.
        let want = match want.map(|t| cx.resolve(t).target()) {
            None | Some(Ty::Param(_) | Ty::Infer(_)) => return looked,
            Some(want) => want,
        };
        self.through_until(n, looked, cx, |ty| match (ty, want) {
            (Ty::Named(a, _), Ty::Named(b, _)) => a == b,
            _ => false,
        })
    }

    /// What a method is called on: the handle if there is one for it, or else what is behind.
    pub(super) fn receiver<'a>(
        &self,
        n: &'a Node,
        name: &str,
        looked: Looked,
        cx: &mut Cx<'a>,
    ) -> Looked {
        // The end of a handle is its own, also where some type has a `drop` for itself.
        if name == "drop" || cx.resolve(looked.ty).behind().is_none() {
            return looked;
        }
        self.through_until(n, looked, cx, |ty| {
            let own = ty.handle().map(|of| format!("{LIBRARY}::{of}::{name}"));
            own.is_some_and(|own| self.sigs.function(&own).is_some())
                || self.of_handle(ty, name).is_some()
        })
    }

    /// `fn add(self: &Rc<Self>, ..)` in an `impl` of what is behind a handle of type `ty`.
    pub(super) fn of_handle(&self, ty: Ty, name: &str) -> Option<String> {
        let (inner, _) = ty.behind()?;
        let own = self.sigs.own_name(inner, name)?;
        let first = self.sigs.function(&own)?.params.first()?;
        (first.target().handle()? == ty.handle()?).then_some(own)
    }

    /// `held = value;` puts another handle there, or a value behind the one that is there.
    /// The value is the child `at` of the statement.
    pub(super) fn assign_handle<'a>(
        &mut self,
        s: &'a Node,
        at: usize,
        target: &Looked,
        cx: &mut Cx<'a>,
    ) {
        let whole = cx.resolve(target.ty);
        let got = self.child(s, at, cx, |c, v, cx| c.value(v, None, cx));
        let Some(got) = got else {
            return;
        };
        if cx.resolve(got).handle() == whole.handle() && cx.takes(&s.kids[at], whole, got) {
            cx.note(s, whole);
            return self.renew(s, target, cx);
        }
        let Some(inner) = Self::step(target, cx) else {
            return;
        };
        let want = cx.resolve(inner.ty);
        if !cx.takes(&s.kids[at], want, got) {
            self.child(s, at, cx, |c, v, cx| {
                c.mismatch(cx, v, want, got, "assigned value");
            });
            return;
        }
        s.ty.set_behind(whole, want);
        self.change(s, s, &inner, cx);
    }

    /// `*x` as a value for a variable that was lent: a copy of what is there, which stays where
    /// it is. Gives the type of the copy, unless that is one in any case.
    pub(super) fn copied_out<'a>(
        &mut self,
        n: &'a Node,
        looked: &Looked,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let of = n
            .kids
            .first()
            .filter(|_| n.kind == Kind::Unary && n.val == "*")?;
        let var = cx.lookup(&of.val).filter(|_| of.kind == Kind::Var)?;
        let is_lent = matches!(cx.vars[var].ty, Some(Ty::Ref(..) | Ty::Slice(..)));
        let ty = cx.resolve(looked.ty);
        let is_list = matches!(ty, Ty::Arr(..) | Ty::Slice(..));
        let is_copied = is_list || self.sigs.is_owned(ty) && self.sigs.without_copy(ty).is_none();
        if !is_lent || !is_copied {
            return None;
        }
        cx.note_target(n, COPIED, &[]);
        let copy = match ty.element().filter(|_| is_list) {
            Some(e) => Ty::Vec(e.leak()),
            None => ty,
        };
        cx.note(n, copy);
        Some(copy)
    }

    /// `*place`: what is behind it, or the place itself.
    pub(super) fn starred<'a>(&mut self, n: &'a Node, cx: &mut Cx<'a>) -> Option<Looked> {
        let looked = self.child(n, 0, cx, |c, x, cx| c.look(x, None, cx))?;
        if !self.sigs.leads.is_empty() && self.starred_lead(n, &looked, cx) {
            return None;
        }
        Some(self.through(&n.kids[0], looked, cx))
    }
}
