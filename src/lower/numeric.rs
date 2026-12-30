//! Operators between values of a type parameter that has to calculate, as in
//! `fn dot<T: Mul<Output = T> + Add<Output = T>>(..)`. For one of the numbers they are what they
//! are anywhere else. A type of the program has functions for them, `add` and `mul`, which are
//! only known here, where the parameter stands for the type.

use super::{Lowerer, R};
use crate::ast::Node;
use crate::check;
use crate::defs::last_part;
use crate::ir::Expr;
use crate::types::{Ty, BIG, BUILTIN_TYPES};

/// A function of the program with its type arguments.
type Function = (&'static str, &'static [Ty]);

impl<'a> Lowerer<'a> {
    /// The function that the operator `n` calls, if the type parameter of its first operand
    /// stands for a type of the program here. `end` goes after the name, as in `add_assign`.
    fn operator_of_param(&self, n: &Node, end: &str) -> R<Option<Function>> {
        if self.generics.is_empty() || n.target.get().is_some() {
            return Ok(None);
        }
        let Some(first) = n.kids.first() else {
            return Ok(None);
        };
        let ty = match first.ty.get() {
            Some(written) if written.any(&mut |t| matches!(t, Ty::Param(_))) => self.seen(first)?,
            _ => return Ok(None),
        };
        let is_own = matches!(ty, Ty::Named(name, _) if !BUILTIN_TYPES.contains(&name));
        let Some(function) = check::operator_function(&n.val, n.kids.len()).filter(|_| is_own)
        else {
            return Ok(None);
        };
        let function = format!("{function}{end}");
        let Some((full, args)) = self.types.function_for(ty, &function, &[]) else {
            return match end.is_empty() {
                true => Err(format!(
                    "`{}` has no function `{function}`, which `{}` calls here; write it in `impl {} {{ .. }}`",
                    ty.name(),
                    n.val,
                    last_part(&ty.name())
                )),
                false => Ok(None),
            };
        };
        let other = match n.kids.get(1) {
            Some(other) => self.seen(other)?,
            None => return Ok(Some((full, args))),
        };
        // `mul_f64` for another type on the right side.
        let all = std::iter::once(full).chain(self.types.with_operand(full));
        for full in all {
            let sig = self.types.function(full);
            let takes = sig.and_then(|sig| {
                let param = sig.params.get(1)?;
                Some(self.types.filled(*param, &sig.generics, args).target())
            });
            if takes == Some(other) {
                return Ok(Some((crate::types::intern(full), args)));
            }
        }
        Err(format!(
            "`{}` has no function for `{}` with a `{}` on the right side",
            ty.name(),
            n.val,
            other.name()
        ))
    }

    /// `a + b` or `-a`, if it is a call here. What the operands are is only looked at, as it is
    /// for numbers, so a function that takes them over gets copies.
    pub(super) fn calculated(&mut self, n: &'a Node) -> R<Option<Vec<Expr>>> {
        let Some((full, args)) = self.operator_of_param(n, "")? else {
            return Ok(None);
        };
        self.with_copies(n, full, args).map(Some)
    }

    /// `a += b`, whose sides are the parts of `n`, for a type with a function `add_assign`.
    pub(super) fn calculated_in_place(&mut self, n: &'a Node) -> R<bool> {
        let Some((full, args)) = self.operator_of_param(n, "_assign")? else {
            return Ok(false);
        };
        let values = self.with_copies(n, full, args)?;
        self.discard(values);
        Ok(true)
    }

    pub(super) fn with_copies(
        &mut self,
        n: &'a Node,
        full: &'static str,
        args: &'static [Ty],
    ) -> R<Vec<Expr>> {
        let copies = std::mem::replace(&mut self.copies, true);
        let prepared = self.prepared(n, full, args);
        self.copies = copies;
        let (callee, args, ret) = prepared?;
        self.invoke(callee, args, ret)
    }

    /// `T::from(x)`, where `T` stands for the type `to`: a number that has room for `x`, or what
    /// a function of the program makes of it.
    pub(super) fn made_from(&mut self, n: &'a Node, to: Ty) -> R<Vec<Expr>> {
        let from = self.ty(&n.kids[0])?;
        if from == to {
            return self.value_of(&n.kids[0], to);
        }
        let is_number = |t: Ty| t.is_whole() || t.has_point() || t.is_wide() || t == Ty::Char;
        if is_number(from) && (is_number(to) || to == BIG) {
            let function = match to {
                BIG => "big".to_string(),
                _ => format!("to_{}", to.name()),
            };
            return self.special(n, &function);
        }
        let Some((full, _, args)) = self.types.conversion(from, to) else {
            return Err(format!(
                "nothing says how a `{}` is made of a `{}`; write `impl From<{1}> for {0}`",
                to.name(),
                from.name()
            ));
        };
        let (full, args) = (crate::types::intern(full), Ty::leak_all(&args));
        let (callee, args, ret) = self.prepared(n, full, args)?;
        self.invoke(callee, args, ret)
    }

    /// `list.sum()` of values of a type parameter that stands for a type of the program, which
    /// says itself what their sum is.
    pub(super) fn own_total(&mut self, n: &'a Node, name: &str, of: Ty) -> R<Option<Vec<Expr>>> {
        let is_own = matches!(of, Ty::Named(name, _) if !BUILTIN_TYPES.contains(&name));
        if !matches!(name, "std::vec::sum" | "std::vec::product") || !is_own || self.sigs.runtime {
            return Ok(None);
        }
        let function = last_part(name);
        let Some((full, args)) = self.types.function_for(of, function, &[]) else {
            return Err(format!(
                "`{}` does not say what the `{function}` of several is; write `impl std::iter::{}{} for {0}`",
                of.name(),
                function[..1].to_uppercase(),
                &function[1..]
            ));
        };
        self.with_copies(n, full, args).map(Some)
    }
}
