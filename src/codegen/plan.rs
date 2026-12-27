//! Register planning: which declarations of a function live in callee-saved
//! registers, and how many frame slots the rest need.

use crate::asm::Reg;
use crate::ast::{Kind, Node};

/// Registers handed to variables: callee-saved on Windows x64 and untouched by
/// the runtime stubs in `link.rs`.
pub(super) const VAR_REGS: [Reg; 5] = [Reg::Rbx, Reg::R12, Reg::R13, Reg::R14, Reg::R15];
/// Registers that carry the arguments of a call, in order. They are free to
/// clobber in the callee and across calls, so a callee moves each one to its
/// home (a variable register or a frame slot) first thing.
pub(super) const ARG_REGS: [Reg; 4] = [Reg::Rdi, Reg::Rsi, Reg::R8, Reg::R9];

/// Whether a function with this many parameters takes them in registers; with
/// more, all of them go on the stack.
pub(super) fn register_args(params: usize) -> bool {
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

/// Which declarations get registers. Declarations are numbered in source order:
/// parameters first, then every `let`.
pub(super) struct Plan {
    pub(super) regs: Vec<Option<Reg>>,
    /// Frame slots taken by `let`s that stay in memory (an array takes its length word too).
    pub(super) memory_slots: usize,
}

struct Usage {
    scopes: Vec<Vec<(String, usize)>>,
    weights: Vec<u64>,
    /// Frame slots each declaration needs: 1, or `len + 1` for an array.
    sizes: Vec<usize>,
}

/// Frame slots a `let` with this initializer needs.
pub(super) fn slots_for(init: &Node) -> usize {
    match init.kind {
        Kind::ArrayLit => init.kids.len() + 1,
        Kind::ArrayRepeat => array_len(init) + 1,
        _ => 1,
    }
}

pub(super) fn array_len(init: &Node) -> usize {
    match init.kind {
        Kind::ArrayRepeat => init.kids[1].val.parse().unwrap_or(0),
        _ => init.kids.len(),
    }
}

impl Usage {
    fn declare(&mut self, name: &str, slots: usize) {
        let id = self.weights.len();
        self.weights.push(0);
        self.sizes.push(slots);
        if let Some(scope) = self.scopes.last_mut() {
            scope.push((name.to_string(), id));
        }
    }

    fn used(&mut self, name: &str, loops: u32) {
        let found = self
            .scopes
            .iter()
            .rev()
            .find_map(|s| s.iter().rev().find(|(n, _)| n == name).map(|(_, id)| *id));
        if let Some(id) = found {
            let w = LOOP_WEIGHT.pow(loops.min(MAX_LOOP_LEVELS));
            self.weights[id] = self.weights[id].saturating_add(w);
        }
    }

    fn block(&mut self, b: &Node, loops: u32) {
        self.scopes.push(Vec::new());
        for s in &b.kids {
            self.stmt(s, loops);
        }
        self.scopes.pop();
    }

    fn stmt(&mut self, s: &Node, loops: u32) {
        match s.kind {
            Kind::Let | Kind::LetMut => {
                self.expr(&s.kids[1], loops);
                self.declare(&s.val, slots_for(&s.kids[1]));
            }
            Kind::Assign => {
                self.expr(&s.kids[0], loops);
                self.used(&s.val, loops);
            }
            Kind::AssignIndex => {
                for k in &s.kids {
                    self.expr(k, loops);
                }
                self.used(&s.val, loops);
            }
            Kind::If => {
                self.expr(&s.kids[0], loops);
                self.block(&s.kids[1], loops);
                match s.kids.get(2) {
                    Some(e) if e.kind == Kind::If => self.stmt(e, loops),
                    Some(e) => self.block(e, loops),
                    None => {}
                }
            }
            Kind::While => {
                self.expr(&s.kids[0], loops + 1);
                self.block(&s.kids[1], loops + 1);
            }
            Kind::Return | Kind::ExprStmt => {
                for k in &s.kids {
                    self.expr(k, loops);
                }
            }
            _ => {}
        }
    }

    fn expr(&mut self, n: &Node, loops: u32) {
        if matches!(n.kind, Kind::Var | Kind::Index) {
            self.used(&n.val, loops);
        }
        for k in &n.kids {
            self.expr(k, loops);
        }
    }
}

/// Whether a `return` anywhere in the block returns a call of `name` with `arity` arguments.
fn returns_own_call(n: &Node, name: &str, arity: usize) -> bool {
    let tail = n.kind == Kind::Return
        && n.kids
            .first()
            .is_some_and(|v| v.kind == Kind::Call && v.val == name && v.kids.len() == arity);
    tail || n.kids.iter().any(|k| returns_own_call(k, name, arity))
}

pub(super) fn plan(f: &Node) -> Plan {
    let params = &f.kids[0].kids;
    let mut usage = Usage {
        scopes: vec![Vec::new()],
        weights: Vec::new(),
        sizes: Vec::new(),
    };
    for p in params {
        usage.declare(&p.val, 1);
    }
    // A function that returns a call of itself runs its body again and again.
    let tail_loops = u32::from(returns_own_call(&f.kids[3], &f.val, params.len()));
    usage.block(&f.kids[3], tail_loops);
    let in_regs = register_args(params.len());
    let min_weight = |i: usize| {
        if in_regs && i < params.len() {
            PARAM_MIN_WEIGHT
        } else {
            REG_MIN_WEIGHT
        }
    };
    let mut order: Vec<usize> = (0..usage.weights.len())
        .filter(|&i| usage.sizes[i] == 1 && usage.weights[i] >= min_weight(i))
        .collect();
    order.sort_by(|&a, &b| usage.weights[b].cmp(&usage.weights[a]).then(a.cmp(&b)));
    let mut regs = vec![None; usage.weights.len()];
    for (&decl, &reg) in order.iter().zip(VAR_REGS.iter()) {
        regs[decl] = Some(reg);
    }
    // Parameters that arrive on the stack already have a place; those that
    // arrive in registers need a slot when they get no variable register.
    let first_slot_decl = if in_regs { 0 } else { params.len() };
    let memory_slots = (first_slot_decl..regs.len())
        .filter(|&i| regs[i].is_none())
        .map(|i| usage.sizes[i])
        .sum();
    Plan { regs, memory_slots }
}
