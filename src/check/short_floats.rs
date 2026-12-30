//! Which literal or variable has to be a number of another kind when two meet that never go
//! together: an `f64` and an `f32`, or an `i64` and one of 128 bits.
//!
//! `let mut sum = 0.0;` is an `f64` as long as nothing says otherwise, and every value has the
//! type it was given when it was made. When an `f32` is added to it, it was meant to be one from
//! the start: nothing else can be, since the two never go together. So the fix is to say that
//! where the number comes from. `let mut sum = 0;` to which a `u128` is added is the same.

use crate::ast::{Kind, Node};
use crate::defs::FnSig;
use crate::diag::Fix;
use crate::names;
use crate::patch::PatchOp;
use crate::printer;
use crate::types::{Ty, I128, LEN, U128, U64};

use super::context::Cx;
use super::Checker;

/// What a literal is by itself, and what it has to be.
#[derive(Clone, Copy)]
struct Change {
    from: Ty,
    to: Ty,
}

impl Change {
    const ALL: [Change; 3] = [
        Change {
            from: Ty::F64,
            to: Ty::F32,
        },
        Change {
            from: Ty::I64,
            to: U128,
        },
        Change {
            from: Ty::I64,
            to: I128,
        },
    ];

    /// Whether a literal has this type by itself. A whole number of which nothing has said the
    /// kind yet is as good as an `i64` here.
    fn is_from(self, ty: Ty) -> bool {
        ty == self.from
            || self.from == Ty::I64 && matches!(ty, Ty::Unkinded(_))
            || self.to == U64 && ty == LEN
    }

    /// The type with the one for every other in it.
    fn made(self, ty: Ty) -> Ty {
        ty.map(&mut |t| self.is_from(t).then_some(self.to))
    }

    /// The change that makes one of the two types the other, when nothing else is wrong.
    fn between(a: Ty, b: Ty) -> Option<Change> {
        let mut all = Change::ALL.into_iter();
        all.find(|c| a != b && c.made(a) == c.made(b))
    }
}

/// The types that a value of type `ty` would have if its literals were numbers of another kind.
pub(super) fn others_of(ty: Ty) -> impl Iterator<Item = Ty> {
    let all = Change::ALL.into_iter().map(move |how| how.made(ty));
    all.filter(move |made| *made != ty)
}

/// The value a block ends with.
fn last_value(block: &Node) -> Option<&Node> {
    block.kids.last().filter(|v| crate::ast::is_value(v))
}

impl<'s> Checker<'s> {
    /// The fix for a value of type `got` in the place of a `want`, when all that is wrong is
    /// that a literal is a number of the usual kind.
    pub(super) fn made_short(&self, cx: &Cx<'_>, n: &Node, want: Ty, got: Ty) -> Option<Fix> {
        let how = Change::between(want, got)?;
        if how.made(got) != got {
            return self.short_from(cx, n, how);
        }
        // The value is one already, so it is its place that has to be one.
        let mut around = Vec::new();
        let mut at = cx.f;
        for (_, i) in &cx.path {
            around.push(at);
            at = at.kids.get(*i)?;
        }
        around.iter().rev().take(4).find_map(|n| match n.kind {
            Kind::Assign => self.short_variable(cx, &n.val, how),
            Kind::AssignIndex => self.short_from(cx, &n.kids[0], how),
            Kind::If => n.kids[1..]
                .iter()
                .filter_map(last_value)
                .find_map(|v| self.short_literal(cx, v, how)),
            Kind::Match => n.kids[1..]
                .iter()
                .filter_map(|arm| last_value(arm.kids.last()?))
                .find_map(|v| self.short_literal(cx, v, how)),
            Kind::ArrayLit => n.kids.iter().find_map(|v| self.short_literal(cx, v, how)),
            // `a.max(b)`, which takes two of any one type.
            Kind::Call if self.takes_any(n) => {
                let is_from = |k: &&Node| k.ty.get().is_some_and(|t| how.is_from(cx.resolve(t)));
                let other = n.kids.iter().find(is_from)?;
                self.short_from(cx, other, how)
            }
            _ => None,
        })
    }

    /// `best = usize::MAX;` or `sizes.push(usize::MAX)` where the numbers there have been taken
    /// for those that go up to `i64::MAX`, and this one would be -1: the fix that says of what
    /// kind they are.
    pub(super) fn made_large(&self, cx: &Cx<'_>, n: &Node, want: Ty, got: Ty) -> Option<Fix> {
        fn is_greatest(n: &Node) -> bool {
            n.kind == Kind::Var && n.val == "u64::MAX" || n.kids.iter().any(is_greatest)
        }
        let is_apart = matches!(cx.resolve(want), Ty::I64 | LEN) && cx.resolve(got) == U64;
        if !is_apart || self.sigs.runtime || !is_greatest(n) {
            return None;
        }
        let how = Change {
            from: Ty::I64,
            to: U64,
        };
        let mut around = vec![cx.f];
        for (_, i) in cx.path.iter().take(cx.path.len().saturating_sub(1)) {
            around.push(around.last()?.kids.get(*i)?);
        }
        // `best = if found { i } else { usize::MAX };`
        let passes_on =
            |n: &&&Node| matches!(n.kind, Kind::If | Kind::Match | Kind::Arm | Kind::Block);
        let around = *around.iter().rev().find(|n| !passes_on(n))?;
        match around.kind {
            Kind::Assign => self.short_variable(cx, &around.val, how),
            Kind::AssignIndex => self.short_from(cx, &around.kids[0], how),
            Kind::Call if self.takes_any(around) => self.short_from(cx, &around.kids[0], how),
            _ => None,
        }
    }

    /// The function that a call goes to, if it is known by now.
    fn called(&self, n: &Node) -> Option<(&'static str, &FnSig)> {
        match n.target.get()? {
            Ty::Named(full, _) => Some((full, self.sigs.function(full)?)),
            _ => None,
        }
    }

    fn takes_any(&self, n: &Node) -> bool {
        let params = self.called(n).map(|(_, f)| f.params.iter());
        params.is_some_and(|mut all| all.any(|p| matches!(p.target(), Ty::Param(_))))
    }

    /// Whether what a call gives is made of the numbers it is called on, so that both are of one
    /// kind. A length or a count of bits is not.
    fn gives_same_kind(&self, n: &Node, how: Change) -> bool {
        if how.from != Ty::I64 {
            return true;
        }
        let Some((full, sig)) = self.called(n) else {
            return false;
        };
        const COUNTS: [&str; 6] = ["count_", "leading_", "trailing_", "ilog", "len", "digits"];
        let of_number = full.strip_prefix("std::i64::");
        let of_number = of_number.or(full.strip_prefix("std::range::"));
        of_number.is_some_and(|name| !COUNTS.iter().any(|c| name.starts_with(c)))
            || sig.ret.any(&mut |t| matches!(t, Ty::Param(_)))
    }

    /// Where the numbers in the value `n`, which are of the usual kind, come from.
    fn short_from(&self, cx: &Cx<'_>, n: &Node, how: Change) -> Option<Fix> {
        match n.kind {
            Kind::Float | Kind::Int => self.short_literal(cx, n, how),
            Kind::Unary | Kind::Binary => {
                let is_long = |k: &&Node| k.ty.get().is_some_and(|t| how.is_from(cx.resolve(t)));
                let mut kids = n.kids.iter().filter(is_long);
                kids.find_map(|k| self.short_from(cx, k, how))
            }
            Kind::Var => self.short_variable(cx, n.val.split('.').next().unwrap_or(&n.val), how),
            Kind::Index | Kind::Ref | Kind::ArrayLit | Kind::ArrayRepeat | Kind::Range => {
                self.short_from(cx, n.kids.first()?, how)
            }
            Kind::Call if n.val == "clone" => self.short_from(cx, n.kids.first()?, how),
            Kind::Call if n.val.starts_with('.') && self.gives_same_kind(n, how) => {
                // `text.parse().unwrap_or(0.0)`, where only the literal is one by itself.
                let mut parts = n.kids.iter();
                parts.find_map(|k| self.short_from(cx, k, how))
            }
            Kind::Lambda => self.short_from(cx, last_value(n.kids.last()?)?, how),
            _ => None,
        }
    }

    fn short_literal(&self, cx: &Cx<'_>, n: &Node, how: Change) -> Option<Fix> {
        let is_number = |n: &Node| matches!(n.kind, Kind::Float | Kind::Int);
        let is_literal = is_number(n) || n.kind == Kind::Unary && is_number(&n.kids[0]);
        let path = cx.path_of(n).filter(|_| is_literal)?;
        let ty = how.to.name();
        let text = format!("to_{ty}({})", printer::print_snippet(n));
        Some(Fix::new(
            match how.to {
                U128 => format!("make it a `{ty}`"),
                _ => format!("make it an `{ty}`"),
            },
            PatchOp::replace(path, n.hash(), text),
        ))
    }

    fn short_variable(&self, cx: &Cx<'_>, name: &str, how: Change) -> Option<Fix> {
        let var = cx.lookup(name).map(|i| &cx.vars[i])?;
        let Some(decl) = var.decl else {
            return self.short_start(cx, name, how);
        };
        let init = decl.kids.get(1)?;
        if decl.kind == Kind::LetTuple {
            // `let (mut x, mut y) = (0.0, 0.0);`
            let parts = names::parts(&decl.val).filter(|_| init.kind == Kind::StructLit)?;
            let at = parts
                .iter()
                .position(|p| p.trim_start_matches("mut ") == name)?;
            return self.short_from(cx, init.kids.get(at)?.kids.first()?, how);
        }
        let is_free = decl.kids[0].val == "_";
        let ty = cx.resolve(var.ty?);
        // A range has no kind in its type, only its ends say it.
        if how.made(ty) == ty {
            return self.short_from(cx, init, how);
        }
        self.declare_as(cx, is_free.then_some(decl), how.made(ty))
    }

    /// `0.0` in `v.fold(0.0, |sum, x| sum + x)`, for the name of what it goes on with, and where
    /// the variable of a loop starts.
    fn short_start(&self, cx: &Cx<'_>, name: &str, how: Change) -> Option<Fix> {
        let mut at = cx.f;
        let mut found = None;
        for (_, i) in &cx.path {
            let next = at.kids.get(*i)?;
            let is_given = |b: &Node| b.kind == Kind::Bind && names::all(&b.val).any(|n| n == name);
            let place = next.kids.iter().position(is_given);
            if let (Kind::Call, Kind::Lambda, Some(place)) = (at.kind, next.kind, place) {
                // What a fold goes on with, or an element of the list.
                let starts = *i == 2 && place == 0;
                found = at.kids.get(usize::from(starts));
            }
            let is_loop = match at.kind {
                Kind::ForRange | Kind::ForThrough => at.val == name,
                Kind::ForEach => names::of_loop(&at.val).1 == name,
                _ => false,
            };
            if is_loop {
                found = Some(&at.kids[0]);
            }
            at = next;
        }
        self.short_from(cx, found?, how)
    }
}
