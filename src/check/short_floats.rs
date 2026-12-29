//! Which literal or variable has to be an `f32` when one meets an `f64`.
//!
//! `let mut sum = 0.0;` is an `f64` as long as nothing says otherwise, and every value has the
//! type it was given when it was made. When an `f32` is added to it, it was meant to be one from
//! the start: nothing else can be, since the two never go together. So the fix is to say that
//! where the number comes from.

use crate::ast::{Kind, Node};
use crate::diag::Fix;
use crate::names;
use crate::patch::PatchOp;
use crate::printer;
use crate::types::Ty;

use super::context::Cx;
use super::Checker;

/// The type with an `f32` for every `f64` in it.
fn short(ty: Ty) -> Ty {
    ty.map(&mut |t| (t == Ty::F64).then_some(Ty::F32))
}

/// Whether the two are the same but for the kind of the numbers with a point in them.
fn differ_in_length(a: Ty, b: Ty) -> bool {
    a != b && short(a) == short(b)
}

/// The value a block ends with.
fn last_value(block: &Node) -> Option<&Node> {
    block.kids.last().filter(|v| crate::ast::is_value(v))
}

impl<'s> Checker<'s> {
    /// The fix for a value of type `got` in the place of a `want`, when all that is wrong is
    /// that a literal is an `f64`.
    pub(super) fn made_short(&self, cx: &Cx<'_>, n: &Node, want: Ty, got: Ty) -> Option<Fix> {
        if !differ_in_length(want, got) {
            return None;
        }
        if short(got) != got {
            return self.short_from(cx, n);
        }
        // The value is an `f32` already, so it is its place that has to be one.
        let mut around = Vec::new();
        let mut at = cx.f;
        for (_, i) in &cx.path {
            around.push(at);
            at = at.kids.get(*i)?;
        }
        around.iter().rev().take(4).find_map(|n| match n.kind {
            Kind::Assign => self.short_variable(cx, &n.val),
            Kind::AssignIndex => self.short_from(cx, &n.kids[0]),
            Kind::If => n.kids[1..]
                .iter()
                .filter_map(last_value)
                .find_map(|v| self.short_literal(cx, v)),
            Kind::Match => n.kids[1..]
                .iter()
                .filter_map(|arm| last_value(arm.kids.last()?))
                .find_map(|v| self.short_literal(cx, v)),
            Kind::ArrayLit => n.kids.iter().find_map(|v| self.short_literal(cx, v)),
            _ => None,
        })
    }

    /// Where the numbers in the value `n`, which are of type `f64`, come from.
    fn short_from(&self, cx: &Cx<'_>, n: &Node) -> Option<Fix> {
        match n.kind {
            Kind::Float | Kind::Int => self.short_literal(cx, n),
            Kind::Unary | Kind::Binary => {
                let is_long = |k: &&Node| k.ty.get() == Some(Ty::F64);
                let mut kids = n.kids.iter().filter(is_long);
                kids.find_map(|k| self.short_from(cx, k))
            }
            Kind::Var => self.short_variable(cx, n.val.split('.').next().unwrap_or(&n.val)),
            Kind::Index | Kind::Ref => self.short_from(cx, &n.kids[0]),
            Kind::Call if n.val.starts_with('.') || n.val == "clone" => {
                self.short_from(cx, n.kids.first()?)
            }
            _ => None,
        }
    }

    fn short_literal(&self, cx: &Cx<'_>, n: &Node) -> Option<Fix> {
        let is_literal = matches!(n.kind, Kind::Float | Kind::Int)
            || n.kind == Kind::Unary && n.kids[0].kind == Kind::Float;
        let path = cx.path_of(n).filter(|_| is_literal)?;
        let text = format!("to_f32({})", printer::print_snippet(n));
        Some(Fix::new(
            "make it an `f32`",
            PatchOp::replace(path, n.hash(), text),
        ))
    }

    fn short_variable(&self, cx: &Cx<'_>, name: &str) -> Option<Fix> {
        let var = cx.lookup(name).map(|i| &cx.vars[i])?;
        let Some(decl) = var.decl else {
            return self.short_start(cx, name);
        };
        let init = decl.kids.get(1)?;
        if decl.kind == Kind::LetTuple {
            // `let (mut x, mut y) = (0.0, 0.0);`
            let parts = names::parts(&decl.val).filter(|_| init.kind == Kind::StructLit)?;
            let at = parts
                .iter()
                .position(|p| p.trim_start_matches("mut ") == name)?;
            return self.short_from(cx, init.kids.get(at)?.kids.first()?);
        }
        let is_free = decl.kids[0].val == "_";
        self.declare_as(
            cx,
            Some(decl).filter(|_| is_free),
            short(cx.resolve(var.ty?)),
        )
    }

    /// `0.0` in `v.fold(0.0, |sum, x| sum + x)`, for the name of what it goes on with.
    fn short_start(&self, cx: &Cx<'_>, name: &str) -> Option<Fix> {
        let mut at = cx.f;
        let mut found = None;
        for (_, i) in &cx.path {
            let next = at.kids.get(*i)?;
            let starts = at.kind == Kind::Call && *i == 2 && next.kind == Kind::Lambda;
            let first = next.kids.first().filter(|b| b.kind == Kind::Bind);
            if starts && first.is_some_and(|b| b.val.trim_start_matches("mut ") == name) {
                found = Some(&at.kids[1]);
            }
            at = next;
        }
        self.short_from(cx, found?)
    }
}
