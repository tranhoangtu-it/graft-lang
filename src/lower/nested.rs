//! `list.flat_map(|x| other.map(f))`: the chains that a function gives, gone through value by
//! value. What the function does is put in where the next of its chains is called for.

use std::rc::Rc;

use super::flow::Var;
use super::lazy::{End, Lazy};
use super::values::Place;
use super::{add, internal, Lowerer, R};
use crate::ast::Node;
use crate::ir::{Expr, Local, Stmt};
use crate::types::Ty;

/// The values of the chains that a function makes of the values of another one.
pub(super) struct Nested {
    of: Rc<Lazy>,
    from: Ty,
    /// Whether the function only looks at the value it gets.
    lent: bool,
    /// The value for the function, or what stands for one that is only looked at, and one that
    /// goes away with the chain made of it.
    given: Vec<Local>,
    own: Vec<Local>,
    /// Makes the next chain, and frees what belongs to it.
    start: Vec<Stmt>,
    free: Vec<Stmt>,
    chain: Rc<Lazy>,
    /// Whether there is a chain that values can be left in.
    is_open: Local,
}

impl<'a> Lowerer<'a> {
    /// Gets such a chain ready. `tail` is the chain that the function `f` ends in.
    pub(super) fn open_nested(
        &mut self,
        of: Rc<Lazy>,
        (f, tail): (&'a Node, &'a Node),
        from: Ty,
        lent: bool,
    ) -> R<Nested> {
        let ([param], Some(body)) = (&f.kids[..f.kids.len() - 1], f.kids.last()) else {
            return internal("a function of more than one value for each");
        };
        let is_open = self.word_local();
        self.set(is_open, Expr::Const(0));
        let given = match lent {
            true => vec![self.word_local()],
            false => self.locals_of(from)?,
        };
        let own = match lent && !self.lends(&of, from) {
            true => self.locals_of(from)?,
            false => Vec::new(),
        };
        let mark = self.vars.len();
        if !own.is_empty() {
            let owners = self.layouts.owners(from)?;
            let place = Place::Words(own.iter().map(|l| Expr::Get(*l)).collect());
            self.vars.push(Var {
                owners,
                ..Var::plain("", from, place)
            });
        }
        self.names_line = self.line(f);
        let words: Vec<Expr> = given.iter().map(|l| Expr::Get(*l)).collect();
        let mut chain = None;
        let start = self.aside(|s| {
            match lent {
                true => {
                    let place = s.lent(words[0].clone(), from)?;
                    let seen = Ty::Ref(from.leak(), false);
                    s.declare_seen(&param.val, seen, place, Self::name_place)?;
                }
                false => s.declare_all(&param.val, from, words)?,
            }
            let count = body.kids.len();
            for before in &body.kids[..count - 1] {
                s.frames.push(s.vars.len());
                s.stmt(before)?;
                s.frames.pop();
            }
            chain = Some(s.with_zips(tail, true, |s| s.open(tail))?);
            Ok(())
        })?;
        // Nothing finds its variables by name any more, and before the first chain they are
        // empty.
        let mut empty = Vec::new();
        for v in mark..self.vars.len() {
            self.vars[v].name = "";
            let stmts = self.aside(|s| s.emptied(v))?;
            empty.extend(stmts);
        }
        self.out.extend(empty.iter().cloned());
        let mut free = self.aside(|s| s.free_down_to(mark))?;
        free.extend(empty);
        free.push(Stmt::Set(is_open, Expr::Const(0)));
        let Some(chain) = chain else {
            return internal("a function that gives no chain");
        };
        Ok(Nested {
            of,
            from,
            lent,
            given,
            own,
            start,
            free,
            chain,
            is_open,
        })
    }

    /// Writes nothing to be freed into the words of a variable that own something.
    fn emptied(&mut self, var: usize) -> R<()> {
        let v = &self.vars[var];
        let (place, owners) = (v.place.clone(), v.owners.clone());
        if v.is_rest {
            let list = Expr::Text(String::new());
            return self.write(place.part(0, 2), vec![list.clone(), add(list, 8)]);
        }
        for word in owners {
            self.write(place.part(word, 1), vec![Expr::Const(0)])?;
        }
        Ok(())
    }

    /// Puts the next value into `out`, or does what is to be done at the end.
    pub(super) fn pull_nested(&mut self, n: &Nested, ty: Ty, out: &[Local], end: &End) -> R<()> {
        self.again(|s| {
            let next = s.aside(|s| {
                let value = s.next_of(&n.of, n.from, n.lent, &end.deeper())?;
                let mut place = value.place;
                if !n.own.is_empty() {
                    let words = s.read(place, n.from)?;
                    s.put(&n.own, words);
                    place = Place::Words(n.own.iter().map(|l| Expr::Get(*l)).collect());
                }
                let words = match n.lent {
                    true => vec![s.borrowed(place, n.from)?],
                    false => s.read(place, n.from)?,
                };
                s.put(&n.given, words);
                s.out.extend(n.start.iter().cloned());
                s.set(n.is_open, Expr::Const(1));
                Ok(())
            })?;
            s.out.push(Stmt::If(Expr::Get(n.is_open), Vec::new(), next));
            s.pull(&n.chain, ty, out, &End::next_round(n.free.clone()))?;
            s.out.push(Stmt::Break(0));
            Ok(())
        })
    }
}
