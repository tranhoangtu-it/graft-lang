//! Register planning: which word locals of a function live in callee-saved
//! registers, and how many frame slots the rest need.

use crate::asm::Reg;
use crate::ir::{Callee, Expr, Func, Local, Stmt};

/// Registers handed to variables: callee-saved on Windows x64 and untouched by
/// the runtime stubs in `link.rs`.
pub(super) const VAR_REGS: [Reg; 5] = [Reg::Rbx, Reg::R12, Reg::R13, Reg::R14, Reg::R15];
/// Registers that carry the arguments of a call, in order. They are free to
/// clobber in the callee and across calls, so a callee moves each one to its
/// home (a variable register or a frame slot) first thing.
pub(super) const ARG_REGS: [Reg; 4] = [Reg::Rdi, Reg::Rsi, Reg::R8, Reg::R9];

/// Whether a function with this many parameters takes them in registers; with
/// more, all of them go on the stack.
pub(crate) fn register_args(params: usize) -> bool {
    (1..=ARG_REGS.len()).contains(&params)
}

/// A variable earns a register once its weighted use count reaches this.
const REG_MIN_WEIGHT: u64 = 6;
/// A parameter that arrives in a register has to be stored somewhere anyway, so
/// a callee-saved register pays off sooner for it.
const PARAM_MIN_WEIGHT: u64 = 3;
/// Each enclosing loop multiplies the weight of a use by this, up to `MAX_LOOP_LEVELS` levels.
const LOOP_WEIGHT: u64 = 8;
const MAX_LOOP_LEVELS: u32 = 3;

/// Which locals get registers.
pub(super) struct Plan {
    pub(super) regs: Vec<Option<Reg>>,
    /// Frame slots taken by the locals that stay in memory.
    pub(super) memory_slots: usize,
}

struct Usage {
    weights: Vec<u64>,
}

impl Usage {
    fn used(&mut self, local: Local, loops: u32) {
        let w = LOOP_WEIGHT.pow(loops.min(MAX_LOOP_LEVELS));
        self.weights[local] = self.weights[local].saturating_add(w);
    }

    fn block(&mut self, b: &[Stmt], loops: u32) {
        for s in b {
            self.stmt(s, loops);
        }
    }

    fn stmt(&mut self, s: &Stmt, loops: u32) {
        match s {
            Stmt::Set(l, e) => {
                self.expr(e, loops);
                self.used(*l, loops);
            }
            Stmt::Store { at, value, .. }
            | Stmt::Poke { at, value, .. }
            | Stmt::StoreByte { at, value } => {
                self.expr(value, loops);
                self.expr(at, loops);
            }
            Stmt::Fill { value, .. } | Stmt::Do(value) | Stmt::Return(Some(value)) => {
                self.expr(value, loops);
            }
            Stmt::If(c, a, b) => {
                self.expr(c, loops);
                self.block(a, loops);
                self.block(b, loops);
            }
            Stmt::Loop { cond, body, next } => {
                self.expr(cond, loops + 1);
                self.block(body, loops + 1);
                self.block(next, loops + 1);
            }
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Return(None) | Stmt::Door(_) => {}
        }
    }

    fn expr(&mut self, e: &Expr, loops: u32) {
        match e {
            Expr::Const(_)
            | Expr::Addr(..)
            | Expr::FnValue(_)
            | Expr::InnerValue(_)
            | Expr::InnerCode(_)
            | Expr::Text(_)
            | Expr::Data(_)
            | Expr::Table(_)
            | Expr::Site => {}
            Expr::Get(l) => self.used(*l, loops),
            Expr::Load(e, _) | Expr::LoadByte(e, _) | Expr::Len(e) | Expr::Un(_, e) => {
                self.expr(e, loops)
            }
            Expr::Elem { base, index, .. } | Expr::Byte { base, index, .. } => {
                self.expr(base, loops);
                self.expr(index, loops);
            }
            Expr::Bin(_, l, r) | Expr::All(l, r) | Expr::Any(l, r) => {
                self.expr(l, loops);
                self.expr(r, loops);
            }
            Expr::Div { lhs, rhs, .. } => {
                self.expr(lhs, loops);
                self.expr(rhs, loops);
            }
            Expr::Call(callee, args) => {
                if let Callee::Local(l) = callee {
                    self.used(*l, loops);
                }
                for a in args {
                    self.expr(a, loops);
                }
            }
        }
    }
}

/// Whether a `return` anywhere in the block returns a call of the function itself.
fn returns_own_call(block: &[Stmt], symbol: &str, arity: usize) -> bool {
    block.iter().any(|s| match s {
        Stmt::Return(Some(Expr::Call(Callee::Fn(name), args))) => {
            name == symbol && args.len() == arity
        }
        Stmt::If(_, a, b) => {
            returns_own_call(a, symbol, arity) || returns_own_call(b, symbol, arity)
        }
        Stmt::Loop { body, .. } => returns_own_call(body, symbol, arity),
        _ => false,
    })
}

pub(super) fn plan(f: &Func) -> Plan {
    let count = f.locals.len();
    let mut usage = Usage {
        weights: vec![0; count],
    };
    // A function that returns a call of itself runs its body again and again.
    let tail_loops = u32::from(returns_own_call(&f.body, &f.symbol, f.params.len()));
    usage.block(&f.body, tail_loops);
    let in_regs = register_args(f.params.len());
    let mut is_param = vec![false; count];
    for &p in &f.params {
        is_param[p] = true;
    }
    let min_weight = |l: Local| {
        if in_regs && is_param[l] {
            PARAM_MIN_WEIGHT
        } else {
            REG_MIN_WEIGHT
        }
    };
    let mut order: Vec<Local> = (0..count)
        .filter(|&l| f.locals[l] == 0 && usage.weights[l] >= min_weight(l))
        .collect();
    order.sort_by(|&a, &b| usage.weights[b].cmp(&usage.weights[a]).then(a.cmp(&b)));
    let mut regs = vec![None; count];
    for (&local, &reg) in order.iter().zip(VAR_REGS.iter()) {
        regs[local] = Some(reg);
    }
    // Parameters that arrive on the stack already have a place; those that
    // arrive in registers need a slot when they get no variable register, and all do in a
    // function that can be entered in another way.
    let needs_slots = in_regs || !f.doors.is_empty();
    let memory_slots = (0..count)
        .filter(|&l| regs[l].is_none() && (needs_slots || !is_param[l]))
        .map(|l| f.locals[l].max(1))
        .sum();
    Plan { regs, memory_slots }
}
