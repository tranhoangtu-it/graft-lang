//! All functions of a program, and what each says about a call of it: how large it is, what it
//! writes to and whether it ever comes back.

use std::collections::HashMap;

use super::fold::whole;
use super::memory::Writes;
use crate::asm::Rt;
use crate::ir::{Bin, Callee, Expr, Func, Local, Stmt};
use crate::par::par_map;

/// The function of the library that ends the process.
const EXIT: &str = "__exit";

/// Functions of the library for what happens seldom, called by those that are called often. The
/// code for such a call stands aside, and what is around it does not mind it.
const SELDOM: [&str; 16] = [
    "__grow",
    "__alloc_new",
    "__alloc_large",
    "__free_large",
    "__link",
    "__unlink",
    "__new_page",
    "__map_chunk",
    "__flush",
    "__write",
    "__is_console",
    "__lock_late",
    "__make_static",
    "__give_back",
    "__take_back",
    "__inherit_pages",
];

/// Below this many functions one thread looks at them all.
const PARALLEL_MIN: usize = 1000;

/// What runs once, and what only waits for the system. It is not worth the time it takes to make
/// it fast.
const AT_THE_END: [&str; 6] = [
    "__begin",
    "__end",
    "__fault",
    "__write",
    "__is_console",
    "__map_chunk",
];

/// A function of at most this size is always put in place of a call.
const SMALL: usize = 30;
/// The same inside of a loop.
const SMALL_IN_LOOP: usize = 60;
/// The same for the only call there is, first outside of all loops.
const SINGLE: usize = 90;
const SINGLE_IN_LOOP: usize = 300;
/// The same for one that is handed a function it calls.
const WITH_FUNCTION: usize = 400;
/// The same for one that is a value and called where that is known.
const VALUE: usize = 100;
/// More words in its part of the frame would make recursion use up the stack.
const MAX_FRAME: usize = 64;

/// A loop of at most this many rounds, which come to at most this many operations together, is
/// written out.
const MAX_ROUNDS: usize = 8;
const MAX_UNROLLED: usize = 60;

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
    /// The units it calls.
    calls: Vec<u32>,
    /// The parameters that decide which way it goes, by their places in the list.
    asks: Vec<usize>,
    pub(super) writes: Writes,
    pub(super) never_returns: bool,
    /// Whether it is called seldom.
    pub(super) is_seldom: bool,
    /// Whether nobody would notice if it was fast.
    pub(super) is_at_the_end: bool,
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
    asks: Vec<usize>,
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

/// How many operations statements have.
fn stmts_parts(stmts: &[Stmt]) -> usize {
    let mut size = 0;
    each_stmt(stmts, &mut |_| {}, &mut |e| size += 1 + parts(e));
    size
}

/// What a comparison is when these variables have these values; None if that is not all it
/// depends on.
fn known(e: &Expr, vars: &[(Local, i64)]) -> Option<i64> {
    Some(match e {
        Expr::Const(c) => *c,
        Expr::Get(l) => vars.iter().find(|v| v.0 == *l)?.1,
        Expr::Bin(op, a, b) => whole(*op, known(a, vars)?, known(b, vars)?)?,
        _ => return None,
    })
}

/// How often a loop runs that ends after a few rounds, if that can be told from how its
/// variables start and by how much they grow. `start` gives what is known of a variable.
pub(super) fn few_rounds(
    cond: &Expr,
    body: &[Stmt],
    next: &[Stmt],
    start: impl Fn(Local) -> Option<i64>,
) -> Option<usize> {
    let mut locals = Vec::new();
    each(cond, &mut |e| {
        if let Expr::Get(l) = e {
            locals.push(*l);
        }
    });
    locals.dedup();
    let mut vars = Vec::new();
    let mut steps = Vec::new();
    for l in locals {
        vars.push((l, start(l)?));
        // All its new values, and those that come once in every round.
        let mut sets = 0;
        let mut can_skip = false;
        for part in [body, next] {
            each_stmt(
                part,
                &mut |s| {
                    sets += usize::from(matches!(s, Stmt::Set(to, _) if *to == l));
                    can_skip |= matches!(s, Stmt::Continue(_));
                },
                &mut |_| {},
            );
        }
        let always = body.iter().filter(|_| !can_skip).chain(next);
        let step = always.clone().find_map(|s| match s {
            Stmt::Set(to, Expr::Bin(Bin::Add, of, by)) if *to == l && **of == Expr::Get(l) => {
                match **by {
                    Expr::Const(c) => Some(c),
                    _ => None,
                }
            }
            _ => None,
        });
        steps.push(match sets {
            0 => 0,
            1 => step?,
            _ => return None,
        });
    }
    let mut rounds = 0;
    while known(cond, &vars)? != 0 {
        rounds += 1;
        if rounds > MAX_ROUNDS {
            return None;
        }
        for ((_, v), step) in vars.iter_mut().zip(&steps) {
            *v = v.wrapping_add(*step);
        }
    }
    let size = stmts_parts(body) + stmts_parts(next);
    (rounds < 2 || size * rounds <= MAX_UNROLLED).then_some(rounds)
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

/// What a routine writes to. At those that threads talk to each other with, a thread sees what
/// others wrote anywhere.
pub(super) fn routine_writes(rt: Rt) -> Writes {
    match rt {
        Rt::MulMod | Rt::Divide | Rt::Heap | Rt::ThreadHeap(_) => Writes::Nothing,
        _ => Writes::Anything,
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
    fn is_of_the_program(&self) -> bool {
        self.file != u32::MAX
    }

    /// Whether to put it in place of a call in `loops` loops. `is_function` says which of the
    /// arguments are functions that are known, `is_constant` which are constants.
    pub(super) fn is_worth_it(
        &self,
        loops: u32,
        mut is_function: impl Iterator<Item = bool>,
        is_constant: impl Fn(usize) -> bool,
    ) -> bool {
        if self.never_returns || self.is_seldom || self.frame > MAX_FRAME {
            return false;
        }
        let limit = match () {
            () if self.calls_values && is_function.any(|is| is) => WITH_FUNCTION,
            () if self.asks.iter().any(|i| is_constant(*i)) => WITH_FUNCTION,
            () if self.is_value => VALUE,
            () if self.called == 1 && loops > 0 => SINGLE_IN_LOOP,
            () if self.called == 1 => SINGLE,
            () if loops > 0 => SMALL_IN_LOOP,
            () => SMALL,
        };
        self.size <= limit
    }
}

impl Units {
    /// What a unit calls that is too large to be put in place of the call in most cases.
    pub(super) fn surely_called(&self, unit: u32) -> Vec<u32> {
        let calls = self.all[unit as usize].calls.iter().copied();
        let is_out = |at: &u32| {
            let own = &self.all[*at as usize];
            !own.is_worth_it(1, std::iter::empty(), |_| false)
        };
        calls.filter(is_out).collect()
    }

    pub(super) fn find(&self, name: &str) -> Option<u32> {
        self.names.get(name).copied()
    }

    /// Adds a function with its lambdas, which become functions of their own.
    pub(super) fn add(&mut self, mut func: Func, file: u32, line: u32) -> u32 {
        let lambdas = std::mem::take(&mut func.inner);
        let inner = lambdas.into_iter().map(|f| self.add(f, file, line));
        let inner = inner.collect();
        // One that is there already is another one in a program with threads.
        let next = self.all.len() as u32;
        let at = *self.names.entry(func.symbol.clone()).or_insert(next);
        let calls_itself_last = returns_own_call(&func.body, &func.symbol, func.params.len());
        let unit = Unit {
            file,
            line,
            inner,
            size: 0,
            frame: func.locals.iter().sum(),
            called: 0,
            is_value: false,
            calls_values: false,
            calls: Vec::new(),
            asks: Vec::new(),
            writes: Writes::Nothing,
            never_returns: func.symbol == EXIT,
            is_seldom: SELDOM.contains(&func.symbol.as_str()),
            is_at_the_end: AT_THE_END.contains(&func.symbol.as_str()),
            calls_itself_last,
            func,
        };
        match self.all.get_mut(at as usize) {
            Some(old) => *old = unit,
            None => self.all.push(unit),
        }
        at
    }

    /// The function with its lambdas inside, as it was before it was added.
    pub(super) fn whole(&self, unit: u32) -> Func {
        let own = &self.all[unit as usize];
        Func {
            inner: own.inner.iter().map(|i| self.whole(*i)).collect(),
            ..own.func.clone()
        }
    }

    fn facts(&self, unit: &Unit) -> Facts {
        let mut facts = Facts::default();
        let mut writes = Writes::Nothing;
        let mut returns = false;
        let mut asks = Vec::new();
        each_stmt(
            &unit.func.body,
            &mut |s| {
                if !is_own(s) {
                    writes = writes.max(writes_of(s));
                }
                returns |= matches!(s, Stmt::Return(_));
                if let Stmt::If(Expr::Get(l), ..) = s {
                    asks.extend(unit.func.params.iter().position(|p| p == l));
                }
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
                    Expr::Call(Callee::Rt(rt), _) => {
                        facts.writes = facts.writes.max(routine_writes(*rt));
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
        facts.asks = asks;
        facts
    }

    /// Works out what holds for each function, when all of them are there.
    /// `shown` are the functions whose addresses are in a table.
    pub(super) fn study<'s>(&mut self, shown: impl Iterator<Item = &'s str>) {
        for name in shown {
            if let Some(at) = self.find(name) {
                self.all[at as usize].is_value = true;
            }
        }
        let facts: Vec<Facts> = match self.all.len() < PARALLEL_MIN {
            true => self.all.iter().map(|unit| self.facts(unit)).collect(),
            false => par_map(&self.all, |unit| self.facts(unit)),
        };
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
            unit.asks.clone_from(&f.asks);
            unit.calls.clone_from(&f.calls);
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
                    let unit = &mut self.all[*caller as usize];
                    unit.never_returns = true;
                    unit.is_at_the_end |= !unit.is_of_the_program();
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
                    Callee::Rt(rt) => routine_writes(*rt),
                    Callee::Local(_) => Writes::Anything,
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

#[cfg(test)]
mod tests {
    use super::{AT_THE_END, EXIT, SELDOM};
    use crate::link::Os;
    use crate::prelude;

    #[test]
    fn the_functions_that_are_treated_in_another_way_are_there() {
        for os in [Os::Windows, Os::Linux] {
            let library = prelude::library(os).expect("a library");
            for name in SELDOM.iter().chain(&AT_THE_END).chain([&EXIT]) {
                let found = library.function(name).expect("a tree");
                assert!(found.is_some(), "no function `{name}` for {os:?}");
            }
        }
    }
}
