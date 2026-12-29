//! Functions that run only once and own what they use. The value of one is the address of a
//! block on the heap, which starts like that of any other function with the address of its
//! code. Then comes the address of the code that frees what it took along, for one that
//! never runs, or 0; then that itself, and what it was only lent. Whoever calls it frees the
//! block.

use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::Node;
use crate::ir::{Expr, Func, Local, Stmt};
use crate::types::Ty;

/// The words of the block before what the function took along.
const HEAD: usize = 2;

impl<'a> Lowerer<'a> {
    /// What the checker noted that a lambda takes along: the names, the types they have in
    /// it, and whether it gets a copy.
    fn along(&self, n: &'a Node) -> Vec<(&'a str, Ty, bool)> {
        let Some((names, types)) = self.target(n) else {
            return Vec::new();
        };
        let own = names
            .split_whitespace()
            .filter(|name| !name.starts_with('!'));
        own.zip(types)
            .map(|(name, ty)| (&name[1..], *ty, name.starts_with('+')))
            .collect()
    }

    /// Declares what a function took along as its own, at the start of its code. Gives how
    /// many words of the block that are, with those at its start.
    pub(super) fn unpack(&mut self, block: Local, along: &[(&'a str, Ty)]) -> R<usize> {
        let mut at = HEAD;
        for (name, ty) in along {
            let width = self.layouts.width(*ty)?;
            let mut words = Place::at(Expr::Get(block)).part(at, width).words(width);
            self.hold_all(&mut words);
            self.declare(name, *ty, words)?;
            at += width;
        }
        Ok(at)
    }

    pub(super) fn lambda_once(&mut self, n: &'a Node, function: Ty) -> R<Expr> {
        let Ty::Fn(params, ret) = function else {
            return internal("a lambda that is no function");
        };
        let taken = self.along(n);
        let mut own = Vec::new();
        for (name, ty, is_copy) in &taken {
            let Some(spot) = self.variable(name)? else {
                return internal(format!("no variable `{name}`"));
            };
            let more = self.after(&mut own, |s| match is_copy {
                true => s.clone_of(spot.ty, spot.place),
                false => s.take(spot),
            })?;
            if more.len() != self.layouts.width(*ty)? {
                return internal(format!("`{name}` as a `{}`", ty.name()));
            }
            own.extend(more);
        }
        self.hold_all(&mut own);
        let along: Vec<(&'a str, Ty)> = taken.iter().map(|(name, ty, _)| (*name, *ty)).collect();
        let number = self.inner.len();
        let symbol = format!("{} lambda {number}", self.symbol);
        let (func, given, _) =
            self.inner_function(symbol, *ret, |s| s.lambda_body(n, params, Some(&along)))?;
        self.inner.push(func);
        let is_owned = along.iter().any(|(_, ty)| self.layouts.is_owned(*ty));
        let free = match is_owned {
            true => {
                let symbol = format!("{} lambda {number} unused", self.symbol);
                let func = self.inner_function(symbol, Ty::Unit, |s| s.freed(&along))?;
                self.inner.push(func);
                Expr::InnerCode(number + 1)
            }
            false => Expr::Const(0),
        };
        let mut words = vec![Expr::InnerCode(number), free];
        words.extend(own);
        words.extend(given);
        self.once_block(words)
    }

    /// The function that frees what the one in a block took along.
    fn freed(&mut self, along: &[(&'a str, Ty)]) -> R<Func> {
        // It is called by the word that has its address, the second one of the block.
        let [env, block] = [self.word_local(), self.word_local()];
        self.set(block, super::add(Expr::Get(env), -8));
        self.unpack(block, along)?;
        self.leave(0)?;
        let symbol = std::mem::take(&mut self.symbol);
        let title = self.title.clone();
        let mut func = self.finish(symbol, title, Vec::new());
        // The function around both of them has what they need.
        self.needs = std::mem::take(&mut func.needs);
        func.env = Some(env);
        func.knows_threads = false;
        Ok(func)
    }

    fn once_block(&mut self, words: Vec<Expr>) -> R<Expr> {
        let bytes = Expr::Const(8 * words.len() as i64);
        let mut block = self.runtime("__alloc", vec![bytes]);
        self.hold(&mut block);
        self.write(Place::at(block.clone()), words)?;
        Ok(block)
    }

    /// A plain function as one that runs only once.
    pub(super) fn plain_once(&mut self, function: Expr) -> R<Expr> {
        let code = function.load(0);
        self.once_block(vec![code, Expr::Const(0)])
    }

    /// Frees the block of a function that has run.
    pub(super) fn done_once(&mut self, block: Expr) {
        let free = self.runtime("__free", vec![block]);
        self.out.push(Stmt::Do(free));
    }
}
