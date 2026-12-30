//! Questions such as `try_fold` and `max_by_key` at the end of a chain whose values come one
//! after the other. The library has their loops, in `one_by_one.gft`, and they are put in where
//! the chain ends.

use std::rc::Rc;

use super::flow::Var;
use super::lazy::{is_zero, Lazy};
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::{Kind, Node};
use crate::ir::{Expr, Stmt};
use crate::link::Os;
use crate::types::Ty;

/// What the names of the functions of the library start with that are put in where a chain
/// ends in them.
const PUT_IN: &str = "__one_by_one_";

impl<'a> Lowerer<'a> {
    /// A call of a function for lists whose loop over a chain the library has: it is put in here,
    /// as a function of the program is that gives a chain.
    pub(super) fn put_in(&mut self, n: &'a Node, function: &str) -> R<Vec<Expr>> {
        // Those without an answer for an empty list are the others and an error.
        let (inner, asks) = match function {
            "min" | "min_by" | "min_by_key" => (function.replacen("min", "least", 1), true),
            "max" | "max_by" | "max_by_key" => (function.replacen("max", "greatest", 1), true),
            _ => (function.to_string(), false),
        };
        let name = format!("{PUT_IN}{inner}");
        let library = crate::prelude::library(Os::Windows)?;
        let (Some(f), Some(sig)) = (library.function(&name)?, library.sigs.function(&name)) else {
            return internal(format!("no function `{name}` to put in here"));
        };
        let types = self.target(n).map_or(&[] as &[Ty], |(_, types)| types);
        let mark = self.vars.len();
        let is_back = function == "rposition";
        let lazy = match is_back {
            true => self.open_back(&n.kids[0])?,
            false => self.open(&n.kids[0])?,
        };
        let mut given = Vec::new();
        for (k, param) in n.kids[1..].iter().zip(&sig.params[1..]) {
            let ty = self.types.filled(*param, &sig.generics, types);
            let mut words = self.value_of(k, ty)?;
            self.hold_all(&mut words);
            given.push((ty, words));
        }
        if is_back {
            given.push((Ty::I64, vec![self.known_size(&lazy)?]));
        }
        let ret = self.types.filled(sig.ret, &sig.generics, types);
        let line = self.line(n);
        let own = self.vars.len();
        let sigs = std::mem::replace(&mut self.sigs, &library.sigs);
        let base = std::mem::replace(&mut self.base, own);
        let generics = std::mem::replace(&mut self.generics, sig.generics.clone());
        let args = std::mem::replace(&mut self.args, types);
        let at_line = self.at_line.replace(line);
        let made = self.done_here(f, lazy, given, ret);
        self.sigs = sigs;
        self.base = base;
        self.generics = generics;
        self.args = args;
        self.at_line = at_line;
        let mut made = made?;
        // These only borrow the chain, so what they did not ask for goes with the statement.
        if !matches!(function, "try_fold" | "try_fold_ok" | "rposition") {
            self.chain_is_over(mark, &mut made)?;
        }
        if !asks {
            return Ok(made);
        }
        let Ty::Named("option", [t]) = ret else {
            return internal("no `option`");
        };
        let mut words = vec![Expr::Text(function.to_string())];
        words.extend(self.blame(n));
        let none = self.runtime("__none_in", words);
        self.out.push(Stmt::If(
            is_zero(made[0].clone()),
            vec![Stmt::Do(none)],
            Vec::new(),
        ));
        let at = self.payload(*t)?;
        Ok(made[at..at + self.layouts.width(*t)?].to_vec())
    }

    /// What the body of a function gives whose first parameter is a chain. The variables of it
    /// are gone then.
    fn done_here(
        &mut self,
        f: &'a Node,
        lazy: Rc<Lazy>,
        given: Vec<(Ty, Vec<Expr>)>,
        ret: Ty,
    ) -> R<Vec<Expr>> {
        let own = self.vars.len();
        super::flow::changed_in_place(&f.kids[3], &mut self.in_memory);
        let params = &f.kids[0].kids;
        self.vars.push(Var {
            lazy: Some(lazy),
            ..Var::plain(&params[0].val, Ty::Unit, Place::Words(Vec::new()))
        });
        for (p, (ty, words)) in params[1..].iter().zip(given) {
            self.declare(&p.val, ty, words)?;
        }
        let last = f.kids[3].kids.split_last();
        let Some((last, before)) = last.filter(|(last, _)| last.kind == Kind::Return) else {
            return internal(format!("`{}` does not end in a value", f.val));
        };
        for s in before {
            self.stmt(s)?;
        }
        let mut words = self.value_of(&last.kids[0], ret)?;
        self.hold_all(&mut words);
        self.leave_with(own, &mut words)?;
        Ok(words)
    }
}
