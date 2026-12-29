//! Makes the graph of a function from what lowering gives, with the functions it calls put in
//! place of the calls where that is worth it.
//!
//! The order of the source is the order of the graph. A variable is only a name for a value
//! here: each branch notes what it gives new values, and where branches meet a `Phi` chooses.
//! What was worked out before, on every way to a place, is not worked out again there. For
//! memory that needs to know who can write where, see `memory.rs`.

mod expressions;
mod statements;

use super::fold::Simple;
use super::graph::{Blk, End, Fault, Graph, Loop, Op, QuickMap, Symbol, Target, Val, NONE};
use super::memory::{self, Memory, Writes};
use super::units::{routine_writes, Units};
use crate::asm::Rt;
use crate::ir::{Bin, Callee, Expr, Func};

pub(super) type Res<X> = Result<X, String>;

/// A function that has grown beyond this many instructions takes in no others.
const MAX_INSTS: usize = 6000;

type Key = (Op, [Val; 3]);

/// A function that is being put into the graph: the one all is about, or one it calls.
struct Body<'a> {
    unit: u32,
    func: &'a Func,
    /// Where its variables start.
    vars: usize,
    /// The ways that come back to the call, with what they return.
    returns: Vec<(State, Val)>,
    /// How many of the `known` ones hold on the only way back.
    low: usize,
    /// For one that returns calls of itself: where it starts, and the ways that go there.
    start: Option<Blk>,
    again: Vec<(State, Vec<Val>)>,
}

/// A loop that is being built.
struct Round {
    mark: usize,
    breaks: Vec<State>,
    continues: Vec<State>,
}

/// What holds at the end of a way.
struct State {
    at: Blk,
    /// The variables that got new values since the ways parted, in order.
    vars: Vec<(usize, Val)>,
    memory: Memory,
}

pub(super) struct Builder<'a> {
    pub(super) units: &'a Units,
    pub(super) g: Graph,
    /// What is known about each block of the frame.
    pub(super) blocks: Vec<memory::Block>,
    vars: Vec<Val>,
    /// The variables that got new values, with the old ones.
    log: Vec<(usize, Val)>,
    known: QuickMap<Key, Val>,
    known_log: Vec<Key>,
    pub(super) memory: Memory,
    /// The check that has to come before what is at an address is looked at.
    guards: QuickMap<Val, Val>,
    at: Blk,
    /// Whether the place is reached at all.
    alive: bool,
    depth: u32,
    bodies: Vec<Body<'a>>,
    rounds: Vec<Round>,
}

/// An address: a value, an offset, and the check that has to come first.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    pub(super) base: Val,
    pub(super) offset: i32,
    pub(super) guard: Val,
}

/// The graph of a unit.
pub(super) fn graph(units: &Units, unit: u32) -> Res<Graph> {
    let mut b = Builder {
        units,
        g: Graph::default(),
        blocks: Vec::new(),
        vars: Vec::new(),
        log: Vec::new(),
        known: QuickMap::default(),
        known_log: Vec::new(),
        memory: Memory::default(),
        guards: QuickMap::default(),
        at: 0,
        alive: true,
        depth: 0,
        bodies: Vec::new(),
        rounds: Vec::new(),
    };
    b.g.block(0);
    let func = &units.all[unit as usize].func;
    b.g.params = func.params.len();
    let args = (0..func.params.len()).map(|i| b.placed(Op::Param(i as u32), [NONE; 3]));
    let args: Vec<Val> = args.collect();
    let env = match func.env {
        Some(_) => b.placed(Op::Env, [NONE; 3]),
        None => NONE,
    };
    b.body(unit, &args, env)?;
    if b.alive {
        b.g.blocks[b.at as usize].end = End::Return(NONE);
    }
    Ok(b.g)
}

impl<'a> Builder<'a> {
    // ---- instructions -------------------------------------------------------

    fn own(&mut self) -> Res<&mut Body<'a>> {
        self.bodies
            .last_mut()
            .ok_or_else(|| "internal error: no function".to_string())
    }

    /// Adds an instruction as it is.
    fn placed(&mut self, op: Op, args: [Val; 3]) -> Val {
        let v = self.g.inst(op, args, self.at);
        self.g.blocks[self.at as usize].insts.push(v);
        v
    }

    /// The value of an operation that only depends on its operands.
    pub(super) fn pure(&mut self, mut op: Op, mut args: [Val; 3]) -> Val {
        loop {
            match self.g.simple(op, args) {
                Simple::Keep => break,
                Simple::Is(v) => return v,
                Simple::Become(other, others) => (op, args) = (other, others),
            }
        }
        if op.is_free() {
            return self.g.free(op);
        }
        self.operands(op, args);
        if let Some(v) = self.known.get(&(op, args)) {
            return *v;
        }
        let v = self.placed(op, args);
        self.known.insert((op, args), v);
        self.known_log.push((op, args));
        v
    }

    pub(super) fn bin(&mut self, op: Bin, a: Val, b: Val) -> Val {
        self.pure(Op::Bin(op), [a, b, NONE])
    }

    pub(super) fn number(&mut self, c: i64) -> Val {
        self.g.number(c)
    }

    /// Something that has an effect, or that memory decides about.
    pub(super) fn act(&mut self, op: Op, args: [Val; 3]) -> Val {
        self.placed(op, args)
    }

    /// A check, unless the same one was passed on every way here.
    fn check(&mut self, op: Op, a: Val, b: Val, fault: Fault) -> Val {
        let key = (op, [a, b, NONE]);
        if let Some(v) = self.known.get(&key) {
            return *v;
        }
        self.g.faults.push(fault);
        let i = (self.g.faults.len() - 1) as u32;
        let own = match op {
            Op::NotZero(_) => Op::NotZero(i),
            _ => Op::InRange(i),
        };
        let v = self.placed(own, [a, b, NONE]);
        self.known.insert(key, v);
        self.known_log.push(key);
        v
    }

    fn fault(&mut self, line: u32) -> Res<Fault> {
        let body = self.own()?;
        let (unit, vars) = (body.unit, body.vars);
        Ok(match body.func.place {
            Some((line, site)) => Fault {
                line: self.vars[vars + line],
                site: self.vars[vars + site],
            },
            None => Fault {
                line: self.number(i64::from(line)),
                site: self.g.symbol(Symbol::Site(unit)),
            },
        })
    }

    // ---- ways ---------------------------------------------------------------

    fn new_block(&mut self) -> Blk {
        self.g.block(self.depth)
    }

    /// Goes on in a block, if anything leads there.
    fn start(&mut self, b: Blk) {
        self.at = b;
        self.alive = !self.g.blocks[b as usize].preds.is_empty();
    }

    fn forget(&mut self, mark: usize) {
        for key in self.known_log.drain(mark..) {
            self.known.remove(&key);
        }
        for body in &mut self.bodies {
            body.low = body.low.min(mark);
        }
    }

    fn set(&mut self, var: usize, v: Val) {
        let old = std::mem::replace(&mut self.vars[var], v);
        self.log.push((var, old));
    }

    /// The end of a way. `mark` is where the ways parted in the log.
    fn state(&self, mark: usize) -> State {
        let mut vars: Vec<(usize, Val)> = self.log[mark..]
            .iter()
            .map(|(var, _)| (*var, self.vars[*var]))
            .collect();
        vars.sort_unstable_by_key(|(var, _)| *var);
        vars.dedup();
        State {
            at: self.at,
            vars,
            memory: self.memory.clone(),
        }
    }

    /// Everything as it was at `mark`.
    fn undo(&mut self, mark: usize) {
        for (var, old) in self.log.drain(mark..).rev() {
            self.vars[var] = old;
        }
    }

    /// Ends a way: its state, if it gets here.
    fn leave(&mut self, mark: usize, known: usize) -> Option<State> {
        let state = self.alive.then(|| self.state(mark));
        self.undo(mark);
        self.forget(known);
        self.alive = false;
        state
    }

    /// Goes on where the ways meet. `values` has one for each of them, if they give one.
    fn meet(&mut self, mut ways: Vec<State>, values: &[Val]) -> Val {
        if ways.len() < 2 {
            let Some(way) = ways.pop() else {
                self.alive = false;
                return self.g.free(Op::Undef);
            };
            (self.at, self.alive) = (way.at, true);
            if self.g.blocks[way.at as usize].depth != self.depth {
                // What follows a loop is not part of it.
                self.at = self.new_block();
                self.g.jump(way.at, self.at);
            }
            for (var, v) in way.vars {
                self.set(var, v);
            }
            self.memory = way.memory;
            return values.first().copied().unwrap_or(NONE);
        }
        let to = self.new_block();
        for way in &ways {
            self.g.jump(way.at, to);
        }
        (self.at, self.alive) = (to, true);
        let mut all: Vec<usize> = ways
            .iter()
            .flat_map(|w| w.vars.iter().map(|(var, _)| *var))
            .collect();
        all.sort_unstable();
        all.dedup();
        for var in all {
            let own = ways
                .iter()
                .map(|w| match w.vars.binary_search_by_key(&var, |x| x.0) {
                    Ok(i) => w.vars[i].1,
                    Err(_) => self.vars[var],
                })
                .collect();
            let v = self.phi(own);
            self.set(var, v);
        }
        let mut memories = ways.into_iter().map(|w| w.memory);
        self.memory = memories.next().unwrap_or_default();
        for other in memories {
            self.memory.keep_common(&other);
        }
        match values.is_empty() {
            true => NONE,
            false => self.phi(values.to_vec()),
        }
    }

    fn phi(&mut self, values: Vec<Val>) -> Val {
        if values.iter().all(|v| *v == values[0]) {
            return values[0];
        }
        for v in &values {
            self.escapes(*v);
        }
        self.raw_phi(values)
    }

    fn raw_phi(&mut self, values: Vec<Val>) -> Val {
        self.g.phis.push(values);
        let i = (self.g.phis.len() - 1) as u32;
        self.placed(Op::Phi(i), [NONE; 3])
    }

    // ---- functions ----------------------------------------------------------

    /// Puts a function here. What it returns is left as the value of the last way.
    fn body(&mut self, unit: u32, args: &[Val], env: Val) -> Res<()> {
        let units = self.units;
        let own = &units.all[unit as usize];
        let func = &own.func;
        let vars = self.vars.len();
        for words in &func.locals {
            let v = match *words {
                0 => self.g.free(Op::Undef),
                words => {
                    self.g.frames.push(words as u32);
                    self.blocks.push(memory::Block::default());
                    let frame = (self.g.frames.len() - 1) as u32;
                    self.g.free(Op::Frame(frame, 0))
                }
            };
            self.vars.push(v);
        }
        for (local, v) in func.params.iter().zip(args) {
            self.vars[vars + local] = *v;
        }
        if let Some(local) = func.env {
            self.vars[vars + local] = env;
        }
        let mut body = Body {
            unit,
            func,
            vars,
            returns: Vec::new(),
            low: usize::MAX,
            start: None,
            again: Vec::new(),
        };
        let before = self.at;
        if own.calls_itself_last {
            // Its parameters change from round to round like the variables of a loop.
            self.depth += 1;
            let first = self.new_block();
            self.g.jump(self.at, first);
            self.start(first);
            self.memory.forget_all();
            for local in &func.params {
                let old = self.vars[vars + local];
                self.escapes(old);
                let v = self.raw_phi(vec![old]);
                self.vars[vars + local] = v;
            }
            body.start = Some(first);
        }
        self.bodies.push(body);
        let known = self.known_log.len();
        self.block(&func.body)?;
        if own.calls_itself_last {
            self.rounds_of_itself(before)?;
            self.forget(known);
        }
        Ok(())
    }

    /// Leads the ways that start the function over to its start.
    fn rounds_of_itself(&mut self, before: Blk) -> Res<()> {
        let here = (self.at, self.alive, self.memory.clone());
        let body = self.own()?;
        let Some(first) = body.start else {
            return Ok(());
        };
        let again = std::mem::take(&mut body.again);
        let count = body.func.params.len();
        let (ways, args): (Vec<State>, Vec<Vec<Val>>) = again.into_iter().unzip();
        let mut last = vec![NONE; count];
        if !ways.is_empty() {
            let mark = self.log.len();
            // They meet once for all, and then one by one for each parameter.
            self.meet(ways, &[]);
            for (i, v) in last.iter_mut().enumerate() {
                *v = self.phi(args.iter().map(|a| a[i]).collect());
            }
            self.undo(mark);
            self.g.jump(self.at, first);
        }
        for (i, v) in last.into_iter().enumerate() {
            let phi = self.g.blocks[first as usize].insts[i];
            if let (Op::Phi(p), true) = (self.g.op(phi), v != NONE) {
                self.g.phis[p as usize].push(v);
            }
        }
        self.depth -= 1;
        self.g.loops.push(Loop { before, first });
        (self.at, self.alive, self.memory) = here;
        Ok(())
    }

    /// Puts a function in place of a call of it, and gives what it returns.
    fn inline(&mut self, unit: u32, args: &[Val], env: Val) -> Res<Val> {
        let (vars, log, known) = (self.vars.len(), self.log.len(), self.known_log.len());
        self.body(unit, args, env)?;
        let nothing = self.g.free(Op::Undef);
        let rest = self.alive.then(|| (self.state(self.log.len()), nothing));
        let Some(body) = self.bodies.pop() else {
            return Ok(nothing);
        };
        let falls_through = rest.is_some();
        let (ways, values): (Vec<State>, Vec<Val>) = body.returns.into_iter().chain(rest).unzip();
        self.log.truncate(log);
        self.vars.truncate(vars);
        let holds = match (ways.len(), falls_through) {
            (1, true) => usize::MAX,
            (1, false) => body.low,
            _ => known,
        };
        if holds < self.known_log.len() {
            self.forget(holds.max(known));
        }
        Ok(self.meet(ways, &values))
    }

    fn call(&mut self, callee: &Callee, args: &'a [Expr]) -> Res<Val> {
        let mut words = Vec::with_capacity(args.len() + 1);
        for a in args {
            words.push(self.value(a)?);
        }
        if !self.alive {
            return Ok(self.g.free(Op::Undef));
        }
        let units = self.units;
        let (unit, env) = match callee {
            Callee::Rt(Rt::Heap) => return Ok(self.g.symbol(Symbol::Heap)),
            Callee::Rt(Rt::ThreadHeap(os)) => return Ok(self.pure(Op::State(*os), [NONE; 3])),
            Callee::Rt(rt @ (Rt::System | Rt::MulMod)) => {
                return Ok(self.call_out(Target::Runtime(*rt), words));
            }
            Callee::Rt(rt) => return Ok(self.atomic(*rt, &words)),
            Callee::Fn(name) => match units.find(name) {
                Some(unit) => (unit, NONE),
                None => {
                    let known = [crate::pe::CALL, crate::link::START_THREAD];
                    let Some(routine) = known.into_iter().find(|r| r == name) else {
                        return Err(format!("internal error: no function `{name}`"));
                    };
                    return Ok(self.call_out(Target::Routine(routine), words));
                }
            },
            Callee::Local(local) => {
                let vars = self.own()?.vars;
                let function = self.vars[vars + local];
                match self.code_of(function) {
                    Some(unit) => (unit, function),
                    None => {
                        words.push(function);
                        return Ok(self.call_out(Target::Value, words));
                    }
                }
            }
        };
        let own = &units.all[unit as usize];
        let is_open = self.bodies.iter().any(|b| b.unit == unit);
        let is_small = self.g.insts.len() < MAX_INSTS;
        let is_function = words.iter().map(|v| self.code_of(*v).is_some());
        let is_constant = |i: usize| self.g.constant(words[i]).is_some();
        if !is_open && is_small && own.is_worth_it(self.depth, is_function, is_constant) {
            return self.inline(unit, &words, env);
        }
        let target = match own.func.env {
            Some(_) if env != NONE => {
                words.push(env);
                Target::Lambda(unit)
            }
            _ => Target::Unit(unit),
        };
        let v = self.call_out(target, words);
        if own.never_returns {
            self.alive = false;
        }
        Ok(v)
    }

    /// A real call.
    fn call_out(&mut self, target: Target, args: Vec<Val>) -> Val {
        let writes = match target {
            Target::Unit(unit) | Target::Lambda(unit) => self.units.all[unit as usize].writes,
            Target::Runtime(rt) => routine_writes(rt),
            _ => Writes::Anything,
        };
        for a in &args {
            self.escapes(*a);
        }
        self.others_write(writes);
        self.g.calls.push((target, args));
        let i = (self.g.calls.len() - 1) as u32;
        self.placed(Op::Call(i), [NONE; 3])
    }

    /// Something that is one step for all threads. What memory holds is not known after it.
    fn atomic(&mut self, rt: Rt, words: &[Val]) -> Val {
        let mut args = [NONE; 3];
        for (to, word) in args.iter_mut().zip(words) {
            self.escapes(*word);
            *to = *word;
        }
        self.others_write(routine_writes(rt));
        self.act(Op::Atomic(rt), args)
    }

    /// The code a function value stands for, when that is known.
    fn code_of(&self, v: Val) -> Option<u32> {
        match self.g.op(v) {
            Op::Symbol(i) => match self.g.symbols[i as usize] {
                Symbol::Value(unit) => Some(unit),
                _ => None,
            },
            Op::Frame(frame, 0) => self.lambda(frame),
            _ => None,
        }
    }
}

impl Spot {
    fn plus(self, offset: i32) -> Spot {
        Spot {
            offset: self.offset + offset,
            ..self
        }
    }
}
