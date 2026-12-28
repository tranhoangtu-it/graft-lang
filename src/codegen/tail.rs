//! A function that ends by returning a call of itself jumps back to its start
//! instead of calling: the stack stays flat however deep the recursion goes.

use super::{Gen, Loc, Res};
use crate::asm::Reg;
use crate::ir::{Callee, Expr, Local, Stmt};

impl Gen<'_> {
    /// Emits `return self(args)` as a jump when `value` is such a call; false
    /// (with nothing emitted) when it is anything else.
    ///
    /// The parameters are replaced as one step: an argument must see the old
    /// value of every parameter. Nothing may point into the frame, which the
    /// jump reuses: a borrow of a local would be overwritten by the next round.
    pub(super) fn tail_call(&mut self, value: &Expr) -> Result<bool, String> {
        let Expr::Call(Callee::Fn(symbol), args) = value else {
            return Ok(false);
        };
        if self.inside_expr
            || *symbol != self.func.symbol
            || args.len() != self.func.params.len()
            || args.iter().any(points_into_frame)
        {
            return Ok(false);
        }
        match self.safe_order(args) {
            Some(order) => {
                for i in order {
                    self.replace_param(i, &args[i])?;
                }
            }
            None => {
                for arg in args {
                    self.expr(arg)?;
                    self.a.push_rax();
                }
                for i in (0..args.len()).rev() {
                    self.a.pop_rax();
                    self.store_rax_in_param(i)?;
                }
            }
        }
        let top = self.top;
        self.a.jmp(top);
        Ok(true)
    }

    /// An order of assigning the parameters, one after the other, in which no
    /// argument reads a parameter already replaced. Calls stay in source order;
    /// without them the reverse order is also tried, since the only effect an
    /// argument can still have is a runtime error.
    fn safe_order(&self, args: &[Expr]) -> Option<Vec<usize>> {
        let k = args.len();
        let params = &self.func.params;
        let forward = (0..k).all(|i| (i + 1..k).all(|j| !reads(&args[j], params[i])));
        if forward {
            return Some((0..k).collect());
        }
        let calm = !args.iter().any(|a| a.has_call() || a.has_seq());
        let backward = (0..k).all(|j| (0..j).all(|i| !reads(&args[i], params[j])));
        (backward && calm).then(|| (0..k).rev().collect())
    }

    fn replace_param(&mut self, i: usize, arg: &Expr) -> Res {
        let param = self.func.params[i];
        if *arg == Expr::Get(param) {
            return Ok(());
        }
        self.set(param, arg)
    }

    fn store_rax_in_param(&mut self, i: usize) -> Res {
        match self.locs[self.func.params[i]] {
            Loc::Reg(r) => self.a.mov_rr(r, Reg::Rax),
            Loc::Slot(d) => self.a.store(d, Reg::Rax),
            Loc::Block(_) => return Err("internal error: a block as a parameter".to_string()),
        }
        Ok(())
    }
}

/// Whether the value is, or may be, an address inside this function's frame. What
/// is read from memory never is: such an address is only ever passed on.
fn points_into_frame(e: &Expr) -> bool {
    match e {
        Expr::Addr(..) => true,
        Expr::Elem { base, .. } => points_into_frame(base),
        Expr::Bin(_, l, r) => points_into_frame(l) || points_into_frame(r),
        Expr::Seq(stmts, e) => {
            points_into_frame(e)
                || stmts
                    .iter()
                    .any(|s| matches!(s, Stmt::Set(_, v) if points_into_frame(v)))
        }
        _ => false,
    }
}

fn reads(e: &Expr, local: Local) -> bool {
    let mut found = false;
    e.locals(&mut |l| found |= l == local);
    found
}
