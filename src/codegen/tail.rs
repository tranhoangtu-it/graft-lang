//! A function that ends by returning a call of itself jumps back to its start
//! instead of calling: the stack stays flat however deep the recursion goes.

use super::{contains_call, Gen, Loc, Res};
use crate::asm::Reg;
use crate::ast::{Kind, Node};

impl Gen {
    /// Emits `return name(args)` as a jump when `value` is such a call; false
    /// (with nothing emitted) when it is anything else.
    ///
    /// The parameters are replaced as one step: an argument must see the old
    /// value of every parameter. Nothing may point into the frame, which the
    /// jump reuses: a borrow of a local or an array made on the spot would be
    /// overwritten by the next round.
    pub(super) fn tail_call(&mut self, value: &Node) -> Result<bool, String> {
        if value.kind != Kind::Call
            || value.val != self.name
            || value.kids.len() != self.params.len()
            || value.kids.iter().any(|a| self.points_into_frame(a))
        {
            return Ok(false);
        }
        match self.safe_order(&value.kids) {
            Some(order) => {
                for i in order {
                    self.replace_param(i, &value.kids[i])?;
                }
            }
            None => {
                for arg in &value.kids {
                    self.expr(arg)?;
                    self.a.push_rax();
                }
                for i in (0..self.params.len()).rev() {
                    self.a.pop_rax();
                    self.store_rax_in_param(i)?;
                }
            }
        }
        let top = self.top;
        self.a.jmp(top);
        Ok(true)
    }

    fn param_name(&self, i: usize) -> &str {
        &self.scopes[0][i].0
    }

    /// An order of assigning the parameters, one after the other, in which no
    /// argument reads a parameter already replaced. Calls stay in source order;
    /// without them the reverse order is also tried, since the only effect an
    /// argument can still have is a trap.
    fn safe_order(&self, args: &[Node]) -> Option<Vec<usize>> {
        let k = args.len();
        let reads_later = |i: usize, j: usize| reads(&args[j], self.param_name(i));
        let forward = (0..k).all(|i| (i + 1..k).all(|j| !reads_later(i, j)));
        if forward {
            return Some((0..k).collect());
        }
        let backward = (0..k).all(|j| (0..j).all(|i| !reads(&args[i], self.param_name(j))));
        (backward && !args.iter().any(contains_call)).then(|| (0..k).rev().collect())
    }

    fn replace_param(&mut self, i: usize, arg: &Node) -> Res {
        let loc = self.params[i];
        if arg.kind == Kind::Var && arg.val == self.param_name(i) {
            return Ok(());
        }
        if let Loc::Reg(r) = loc {
            if self.accumulate(r, arg)? {
                return Ok(());
            }
        }
        self.store_value(loc, arg)
    }

    fn store_rax_in_param(&mut self, i: usize) -> Res {
        match self.params[i] {
            Loc::Reg(r) => self.a.mov_rr(r, Reg::Rax),
            Loc::Mem(d) => self.a.store(d, Reg::Rax),
            Loc::Arr(_) => return Err("internal error: array parameter in a tail call".to_string()),
        }
        Ok(())
    }

    fn points_into_frame(&self, n: &Node) -> bool {
        match n.kind {
            Kind::Ref | Kind::ArrayLit | Kind::ArrayRepeat => true,
            Kind::Var => !matches!(self.find(&n.val), Ok(Loc::Reg(_) | Loc::Mem(_))),
            _ => n.kids.iter().any(|k| self.points_into_frame(k)),
        }
    }
}

/// Whether the expression mentions a variable called `name`, or an array of
/// that name through an index.
fn reads(n: &Node, name: &str) -> bool {
    ((n.kind == Kind::Var || n.kind == Kind::Index) && n.val == name)
        || n.kids.iter().any(|k| reads(k, name))
}
