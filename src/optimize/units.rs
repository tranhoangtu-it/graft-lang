//! All functions of a program, and what each says about a call of it: how large it is, what it
//! writes to and whether it ever comes back.

use std::collections::HashMap;

use super::memory::Writes;
use crate::asm::Rt;
use crate::ir::{Callee, Expr, Func, Local, Stmt};
use crate::par::par_map;

/// The function of the library that ends the process.
const EXIT: &str = "__exit";

/// A function of at most this size is always put in place of a call.
const SMALL: usize = 24;
/// The same inside of a loop.
const SMALL_IN_LOOP: usize = 60;
/// The same for the only call there is, and for one that hands over a function it calls.
const SINGLE: usize = 400;
/// The same for one that is a value and called where that is known.
const VALUE: usize = 100;
/// More words in its part of the frame would make recursion use up the stack.
const MAX_FRAME: usize = 64;

pub(super) struct Unit {
    pub(super) func: Func,
    /// Where it was written, for messages.
    pub(super) file: u32,
    pub(super) line: u32,
    /// The units of its lambdas.
    pub(super) inner: Vec<u32>,
    size: usize,
    frame: usize,
    /// How many places call it, and whether it is a value somewhere.
    called: usize,
    is_value: bool,
    calls_values: bool,
    pub(super) writes: Writes,
    pub(super) never_returns: bool,
    /// Whether it returns a call of itself somewhere, which becomes a jump.
    pub(super) calls_itself_last: bool,
}

#[derive(Default)]
pub(super) struct Units {
    pub(super) all: Vec<Unit>,
    names: HashMap<String, u32>,
}

/// What a walk through a function finds.
#[derive(Default)]
struct Facts {
    size: usize,
    writes: Writes,
    calls: Vec<u32>,
    values: Vec<u32>,
    calls_values: bool,
    returns: bool,
}

/// How many operations an expression has.
pub(super) fn parts(e: &Expr) -> usize {
    let mut size = 0;
    each(e, &mut |e| {
        size += match e {
            Expr::Const(_) | Expr::Get(_) | Expr::Addr(..) => 0,
            Expr::Elem { .. } | Expr::Byte { .. } | Expr::Div { .. } => 3,
            Expr::Call(_, args) => 2 + args.len(),
            _ => 1,
        };
    });
    size
}

/// Whether working it out can't fail, changes nothing and costs about as much as a jump.
pub(super) fn is_harmless(e: &Expr) -> bool {
    let mut is_plain = true;
    each(e, &mut |e| {
        is_plain &= matches!(
            e,
            Expr::Const(_) | Expr::Get(_) | Expr::Bin(..) | Expr::Un(..)
        );
    });
    is_plain && parts(e) <= 2
}

/// Calls `f` for the expression and everything in it.
fn each<'e>(e: &'e Expr, f: &mut impl FnMut(&'e Expr)) {
    f(e);
    match e {
        Expr::Load(e, _) | Expr::LoadByte(e, _) | Expr::Len(e) | Expr::Un(_, e) => each(e, f),
        Expr::Elem { base, index, .. } | Expr::Byte { base, index, .. } => {
            each(base, f);
            each(index, f);
        }
        Expr::Bin(_, l, r) | Expr::All(l, r) | Expr::Any(l, r) => {
            each(l, f);
            each(r, f);
        }
        Expr::Div { lhs, rhs, .. } => {
            each(lhs, f);
            each(rhs, f);
        }
        Expr::Call(_, args) => args.iter().for_each(|a| each(a, f)),
        _ => {}
    }
}

/// Calls `f` for every statement and `g` for every expression that stands in one.
fn each_stmt<'s>(stmts: &'s [Stmt], f: &mut impl FnMut(&'s Stmt), g: &mut impl FnMut(&'s Expr)) {
    for s in stmts {
        f(s);
        match s {
            Stmt::Set(_, e) | Stmt::Do(e) | Stmt::Return(Some(e)) => g(e),
            Stmt::Store { at, value, .. }
            | Stmt::Poke { at, value, .. }
            | Stmt::StoreByte { at, value } => {
                g(value);
                g(at);
            }
            Stmt::Fill { value, .. } => g(value),
            Stmt::If(cond, yes, no) => {
                g(cond);
                each_stmt(yes, f, g);
                each_stmt(no, f, g);
            }
            Stmt::Loop { cond, body, next } => {
                g(cond);
                each_stmt(body, f, g);
                each_stmt(next, f, g);
            }
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Return(None) | Stmt::Door(_) => {}
        }
    }
}

/// What the statement itself writes to.
fn writes_of(s: &Stmt) -> Writes {
    match s {
        Stmt::Store { .. } | Stmt::StoreByte { .. } | Stmt::Fill { .. } => Writes::Values,
        Stmt::Poke { .. } => Writes::Anything,
        _ => Writes::Nothing,
    }
}

/// Whether the statement only writes to the frame of its function.
fn is_own(s: &Stmt) -> bool {
    matches!(
        s,
        Stmt::Fill { .. }
            | Stmt::Store {
                at: Expr::Addr(..),
                ..
            }
            | Stmt::Poke {
                at: Expr::Addr(..),
                ..
            }
    )
}

/// Whether the statements return a call of the function itself somewhere.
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

impl Unit {
    /// Whether to put it in place of a call in `loops` loops. `knows` says that it is handed a
    /// function that is known.
    pub(super) fn is_worth_it(&self, loops: u32, knows: bool) -> bool {
        if self.never_returns || self.frame > MAX_FRAME {
            return false;
        }
        let limit = match () {
            () if knows && self.calls_values => SINGLE,
            () if self.is_value => VALUE,
            () if self.called == 1 => SINGLE,
            () if loops > 0 => SMALL_IN_LOOP,
            () => SMALL,
        };
        self.size <= limit
    }
}

impl Units {
    pub(super) fn find(&self, name: &str) -> Option<u32> {
        self.names.get(name).copied()
    }

    /// Adds a function with its lambdas, which become functions of their own.
    pub(super) fn add(&mut self, mut func: Func, file: u32, line: u32) -> u32 {
        let lambdas = std::mem::take(&mut func.inner);
        let inner = lambdas.into_iter().map(|f| self.add(f, file, line));
        let inner = inner.collect();
        let at = self.all.len() as u32;
        self.names.insert(func.symbol.clone(), at);
        let calls_itself_last = returns_own_call(&func.body, &func.symbol, func.params.len());
        self.all.push(Unit {
            file,
            line,
            inner,
            size: 0,
            frame: func.locals.iter().sum(),
            called: 0,
            is_value: false,
            calls_values: false,
            writes: Writes::Nothing,
            never_returns: func.symbol == EXIT,
            calls_itself_last,
            func,
        });
        at
    }

    fn facts(&self, unit: &Unit) -> Facts {
        let mut facts = Facts::default();
        let mut writes = Writes::Nothing;
        let mut returns = false;
        each_stmt(
            &unit.func.body,
            &mut |s| {
                if !is_own(s) {
                    writes = writes.max(writes_of(s));
                }
                returns |= matches!(s, Stmt::Return(_));
            },
            &mut |e| {
                facts.size += 1 + parts(e);
                each(e, &mut |e| match e {
                    Expr::Call(Callee::Fn(name), _) => match self.find(name) {
                        Some(at) => facts.calls.push(at),
                        None => facts.writes = Writes::Anything,
                    },
                    Expr::Call(Callee::Local(_), _) => {
                        facts.calls_values = true;
                        facts.writes = Writes::Anything;
                    }
                    Expr::Call(Callee::Rt(rt), _) if *rt == Rt::System => {
                        facts.writes = Writes::Anything;
                    }
                    Expr::FnValue(name) => facts.values.extend(self.find(name)),
                    Expr::InnerValue(i) | Expr::InnerCode(i) => {
                        facts.values.push(unit.inner[*i]);
                    }
                    _ => {}
                });
            },
        );
        facts.writes = facts.writes.max(writes);
        facts.returns = returns;
        facts
    }

    /// Works out what holds for each function, when all of them are there.
    pub(super) fn study(&mut self) {
        let facts = par_map(&self.all, |unit| self.facts(unit));
        // Who calls whom, the other way round.
        let mut callers: Vec<Vec<u32>> = vec![Vec::new(); self.all.len()];
        for (i, f) in facts.iter().enumerate() {
            for at in &f.calls {
                callers[*at as usize].push(i as u32);
            }
            for at in &f.calls {
                self.all[*at as usize].called += 1;
            }
            for at in &f.values {
                self.all[*at as usize].is_value = true;
            }
            let unit = &mut self.all[i];
            (unit.size, unit.writes) = (f.size, f.writes);
            unit.calls_values = f.calls_values;
        }
        let mut pending: Vec<u32> = (0..self.all.len() as u32).collect();
        while let Some(at) = pending.pop() {
            let writes = self.all[at as usize].writes;
            for caller in &callers[at as usize] {
                let unit = &mut self.all[*caller as usize];
                if unit.writes < writes {
                    unit.writes = writes;
                    pending.push(*caller);
                }
            }
        }
        pending.extend(self.find(EXIT));
        while let Some(at) = pending.pop() {
            for caller in &callers[at as usize] {
                let unit = &self.all[*caller as usize];
                let returns = facts[*caller as usize].returns;
                if !unit.never_returns && !returns && self.ends(&unit.func.body) {
                    self.all[*caller as usize].never_returns = true;
                    pending.push(*caller);
                }
            }
        }
    }

    /// Whether the statements end in a call that never comes back.
    fn ends(&self, stmts: &[Stmt]) -> bool {
        stmts.iter().any(|s| match s {
            Stmt::Do(Expr::Call(Callee::Fn(name), _)) => self
                .find(name)
                .is_some_and(|at| self.all[at as usize].never_returns),
            Stmt::If(_, yes, no) => self.ends(yes) && self.ends(no),
            _ => false,
        })
    }

    /// What an expression writes to.
    pub(super) fn writes_of(&self, e: &Expr) -> Writes {
        let mut writes = Writes::Nothing;
        each(e, &mut |e| {
            if let Expr::Call(callee, _) = e {
                writes = writes.max(match callee {
                    Callee::Fn(name) => match self.find(name) {
                        Some(at) => self.all[at as usize].writes,
                        None => Writes::Anything,
                    },
                    Callee::Rt(Rt::MulMod | Rt::Heap) => Writes::Nothing,
                    _ => Writes::Anything,
                });
            }
        });
        writes
    }

    /// The variables the statements give new values, and what else they write to.
    pub(super) fn written(&self, stmts: &[Stmt], locals: &mut Vec<Local>) -> Writes {
        let mut writes = Writes::Nothing;
        let mut called = Writes::Nothing;
        each_stmt(
            stmts,
            &mut |s| {
                if let Stmt::Set(l, _) = s {
                    locals.push(*l);
                }
                writes = writes.max(writes_of(s));
            },
            &mut |e| called = called.max(self.writes_of(e)),
        );
        writes.max(called)
    }
}
