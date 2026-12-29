//! Makes the graph of a function from what lowering gives, with the functions it calls put in
//! place of the calls where that is worth it.
//!
//! The order of the source is the order of the graph. A variable is only a name for a value
//! here: each branch notes what it gives new values, and where branches meet a `Phi` chooses.
//! What was worked out before, on every way to a place, is not worked out again there. For
//! memory that needs to know who can write where, see `memory.rs`.

use super::fold::Simple;
use super::graph::{Blk, End, Fault, Graph, Loop, Op, QuickMap, Symbol, Target, Val, NONE};
use super::memory::{self, Memory, Writes};
use super::units::{few_rounds, is_harmless, parts, Units};
use crate::asm::Rt;
use crate::codegen::points_into_frame;
use crate::ir::{Bin, Callee, Expr, Func, Local, Stmt, Un};

pub(super) type Res<X> = Result<X, String>;

/// Fields filled with single stores; longer ones take a loop.
const MAX_STORES: usize = 8;
/// A condition of at most this many parts is worked out before a loop and again after every
/// round, so that the loop has one jump and what is before it only runs if the loop does.
const MAX_CONDITION: usize = 24;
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

    fn body_(&mut self) -> Res<&mut Body<'a>> {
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
        let body = self.body_()?;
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
        let body = self.body_()?;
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
        let end = self.g.blocks.len() as Blk;
        self.g.loops.push(Loop { before, first, end });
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
            Callee::Rt(rt) => return Ok(self.call_out(Target::Runtime(*rt), words)),
            Callee::Fn(name) => match units.find(name) {
                Some(unit) => (unit, NONE),
                None if name == crate::pe::CALL => {
                    return Ok(self.call_out(Target::System, words));
                }
                None => return Err(format!("internal error: no function `{name}`")),
            },
            Callee::Local(local) => {
                let vars = self.body_()?.vars;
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
            Target::Runtime(Rt::MulMod) => Writes::Nothing,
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

    // ---- statements ---------------------------------------------------------

    fn block(&mut self, stmts: &'a [Stmt]) -> Res<()> {
        for s in stmts {
            if !self.alive {
                break;
            }
            self.stmt(s)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &'a Stmt) -> Res<()> {
        match s {
            Stmt::Set(l, e) => {
                let v = self.value(e)?;
                let var = self.body_()?.vars + l;
                self.set(var, v);
            }
            Stmt::Store { at, offset, value } => {
                let v = self.value(value)?;
                let to = self.spot(at)?.plus(*offset);
                self.store(Op::Store(to.offset), to, v);
            }
            Stmt::Poke { at, offset, value } => {
                let v = self.value(value)?;
                let to = self.spot(at)?.plus(*offset);
                self.store(Op::Poke(to.offset), to, v);
            }
            Stmt::StoreByte { at, value } => {
                let v = self.value(value)?;
                let to = self.spot(at)?;
                self.store(Op::StoreByte(to.offset), to, v);
            }
            Stmt::Fill {
                local,
                offset,
                count,
                step,
                value,
            } => {
                let v = self.value(value)?;
                let base = self.vars[self.bodies.last().map_or(0, |b| b.vars) + local];
                self.fill(base, *offset, *count, *step, v);
            }
            Stmt::Do(e) => {
                self.value(e)?;
            }
            Stmt::If(cond, yes, no) => self.if_(cond, yes, no)?,
            Stmt::Loop { cond, body, next } => self.loop_(cond, body, next)?,
            Stmt::Break(outwards) | Stmt::Continue(outwards) => {
                let at = self.rounds.len().checked_sub(outwards + 1);
                let at = at.ok_or("internal error: a jump outside a loop")?;
                let state = self.state(self.rounds[at].mark);
                let round = &mut self.rounds[at];
                match s {
                    Stmt::Break(_) => round.breaks.push(state),
                    _ => round.continues.push(state),
                }
                self.alive = false;
            }
            Stmt::Return(value) => self.return_(value.as_ref())?,
            Stmt::Door(_) => return Err("internal error: a door in a release build".to_string()),
        }
        Ok(())
    }

    fn fill(&mut self, base: Val, offset: i32, count: usize, step: i32, v: Val) {
        let mut at = Spot {
            base,
            offset,
            guard: NONE,
        };
        if count <= MAX_STORES {
            for _ in 0..count {
                self.store(Op::Store(at.offset), at, v);
                at.offset += step;
            }
            return;
        }
        let from = self.address(at);
        self.escapes(from);
        self.others_write(Writes::Values);
        let count = count as u32;
        self.act(Op::Fill { count, step }, [from, v, NONE]);
    }

    fn return_(&mut self, value: Option<&'a Expr>) -> Res<()> {
        let body = self.body_()?;
        let (func, start) = (body.func, body.start);
        if let (Some(Expr::Call(Callee::Fn(name), args)), Some(_)) = (value, start) {
            if *name == func.symbol
                && args.len() == func.params.len()
                && !args.iter().any(points_into_frame)
            {
                let mut words = Vec::with_capacity(args.len());
                for a in args {
                    words.push(self.value(a)?);
                }
                if self.alive {
                    let state = self.state(self.log.len());
                    self.body_()?.again.push((state, words));
                    self.alive = false;
                }
                return Ok(());
            }
        }
        let v = match value {
            Some(e) => self.value(e)?,
            None => NONE,
        };
        if !self.alive {
            return Ok(());
        }
        self.alive = false;
        if self.bodies.len() == 1 {
            self.g.blocks[self.at as usize].end = End::Return(v);
            return Ok(());
        }
        // Nothing the caller has got a new value meanwhile.
        let state = self.state(self.log.len());
        let low = self.known_log.len();
        let v = match v {
            NONE => self.g.free(Op::Undef),
            v => v,
        };
        let body = self.body_()?;
        body.returns.push((state, v));
        body.low = low;
        Ok(())
    }

    fn if_(&mut self, cond: &'a Expr, yes: &'a [Stmt], no: &'a [Stmt]) -> Res<()> {
        let [yes_at, no_at] = [self.new_block(), self.new_block()];
        self.jump_if(cond, yes_at, no_at)?;
        let (mark, known) = (self.log.len(), self.known_log.len());
        let before = self.memory.clone();
        self.start(yes_at);
        self.block(yes)?;
        let one = self.leave(mark, known);
        self.memory = before;
        self.start(no_at);
        self.block(no)?;
        let other = self.leave(mark, known);
        self.meet(one.into_iter().chain(other).collect(), &[]);
        Ok(())
    }

    /// A loop of a few rounds as one round after the other.
    fn rounds(&mut self, count: usize, body: &'a [Stmt], next: &'a [Stmt]) -> Res<()> {
        let (mark, known) = (self.log.len(), self.known_log.len());
        let mut over = Vec::new();
        for _ in 0..count {
            if !self.alive {
                break;
            }
            self.rounds.push(Round {
                mark,
                breaks: Vec::new(),
                continues: Vec::new(),
            });
            let inside = self.known_log.len();
            self.block(body)?;
            let own = self.alive.then(|| self.state(mark));
            let round = self.rounds.pop();
            let (breaks, continues) =
                round.map_or_else(Default::default, |r| (r.breaks, r.continues));
            if !continues.is_empty() || own.is_none() {
                self.undo(mark);
                self.forget(inside);
                self.meet(continues.into_iter().chain(own).collect(), &[]);
            }
            self.block(next)?;
            over.extend(breaks);
        }
        if !over.is_empty() {
            over.extend(self.leave(mark, known));
            self.meet(over, &[]);
        }
        Ok(())
    }

    fn loop_(&mut self, cond: &'a Expr, body: &'a [Stmt], next: &'a [Stmt]) -> Res<()> {
        let vars = self.body_()?.vars;
        let start = |l: Local| self.g.constant(self.vars[vars + l]);
        if let Some(count) = few_rounds(cond, body, next, start) {
            return self.rounds(count, body, next);
        }
        let mut locals = Vec::new();
        let mut writes = self.units.writes_of(cond);
        for part in [body, next] {
            writes = writes.max(self.units.written(part, &mut locals));
        }
        locals.sort_unstable();
        locals.dedup();
        let forever = matches!(cond, Expr::Const(c) if *c != 0);
        let turned = !forever && parts(cond) <= MAX_CONDITION;
        let mut over = Vec::new();
        let (mark, known) = (self.log.len(), self.known_log.len());
        if turned {
            let [into, out] = [self.new_block(), self.new_block()];
            self.jump_if(cond, into, out)?;
            self.start(out);
            over.extend(self.alive.then(|| self.state(mark)));
            self.start(into);
            if !self.alive {
                self.meet(over, &[]);
                return Ok(());
            }
        }
        let inside = self.known_log.len();
        self.depth += 1;
        let (before, first) = (self.at, self.new_block());
        self.g.jump(before, first);
        self.start(first);
        self.round_writes(writes);
        let vars = self.body_()?.vars;
        let mut phis = Vec::with_capacity(locals.len());
        for local in locals {
            let old = self.vars[vars + local];
            self.escapes(old);
            let v = self.raw_phi(vec![old]);
            self.set(vars + local, v);
            phis.push((vars + local, v));
        }
        self.rounds.push(Round {
            mark,
            breaks: Vec::new(),
            continues: Vec::new(),
        });
        if !turned && !forever {
            let [into, out] = [self.new_block(), self.new_block()];
            self.jump_if(cond, into, out)?;
            self.start(out);
            over.extend(self.alive.then(|| self.state(mark)));
            self.start(into);
        }
        let start = self.log.len();
        self.block(body)?;
        // The values of a round are those since its start; the phis stand for the rest.
        let own = self.alive.then(|| self.state(start));
        let round = self.rounds.pop();
        let (breaks, continues) = round.map_or_else(Default::default, |r| (r.breaks, r.continues));
        self.undo(start);
        if !continues.is_empty() || own.is_none() {
            self.forget(inside);
        }
        self.meet(continues.into_iter().chain(own).collect(), &[]);
        self.block(next)?;
        if turned && self.alive {
            let [again, out] = [self.new_block(), self.new_block()];
            self.jump_if(cond, again, out)?;
            self.start(out);
            over.extend(self.alive.then(|| self.state(mark)));
            self.start(again);
        }
        if self.alive {
            self.g.jump(self.at, first);
        }
        for (var, phi) in phis {
            if let (Op::Phi(i), true) = (self.g.op(phi), self.alive) {
                let last = self.vars[var];
                self.escapes(last);
                self.g.phis[i as usize].push(last);
            }
        }
        self.depth -= 1;
        let end = self.g.blocks.len() as Blk;
        self.g.loops.push(Loop { before, first, end });
        self.undo(mark);
        self.forget(known);
        over.extend(breaks);
        self.meet(over, &[]);
        Ok(())
    }

    // ---- conditions ---------------------------------------------------------

    /// Goes to `yes` or to `no`.
    fn jump_if(&mut self, e: &'a Expr, yes: Blk, no: Blk) -> Res<()> {
        match e {
            Expr::Un(Un::Not, e) => self.jump_if(e, no, yes),
            Expr::All(l, r) | Expr::Any(l, r) => {
                let next = self.new_block();
                match e {
                    Expr::All(..) => self.jump_if(l, next, no)?,
                    _ => self.jump_if(l, yes, next)?,
                }
                // What is found out here is not known where the first side decided.
                let known = self.known_log.len();
                let before = self.memory.clone();
                self.start(next);
                if self.alive {
                    self.jump_if(r, yes, no)?;
                }
                self.forget(known);
                self.memory.keep_common(&before);
                Ok(())
            }
            _ => {
                let v = self.value(e)?;
                if self.alive {
                    self.decide(v, yes, no);
                }
                Ok(())
            }
        }
    }

    fn decide(&mut self, v: Val, yes: Blk, no: Blk) {
        match self.g.op(v) {
            Op::Const(c) => self.g.jump(self.at, if c != 0 { yes } else { no }),
            Op::Un(Un::Not) => self.g.branch(self.at, self.g.args(v)[0], no, yes),
            _ => self.g.branch(self.at, v, yes, no),
        }
        self.alive = false;
    }

    /// `a && b` and `a || b` as a value of 0 or 1.
    fn both(&mut self, e: &'a Expr, l: &'a Expr, r: &'a Expr) -> Res<Val> {
        let all = matches!(e, Expr::All(..));
        if is_harmless(r) {
            let (a, b) = (self.value(l)?, self.value(r)?);
            return Ok(self.bin(if all { Bin::And } else { Bin::Or }, a, b));
        }
        let [next, decided] = [self.new_block(), self.new_block()];
        match all {
            true => self.jump_if(l, next, decided)?,
            false => self.jump_if(l, decided, next)?,
        }
        let (mark, known) = (self.log.len(), self.known_log.len());
        let before = self.memory.clone();
        let mut ways = Vec::new();
        let mut values = Vec::new();
        self.start(decided);
        if let Some(way) = self.leave(mark, known) {
            ways.push(way);
            values.push(self.number(i64::from(!all)));
        }
        self.memory = before;
        self.start(next);
        if self.alive {
            let v = self.value(r)?;
            if let Some(way) = self.leave(mark, known) {
                ways.push(way);
                values.push(v);
            }
        }
        Ok(self.meet(ways, &values))
    }

    // ---- expressions --------------------------------------------------------

    fn value(&mut self, e: &'a Expr) -> Res<Val> {
        if !self.alive {
            return Ok(self.g.free(Op::Undef));
        }
        Ok(match e {
            Expr::Const(c) => self.number(*c),
            Expr::Get(l) => {
                let vars = self.body_()?.vars;
                self.vars[vars + l]
            }
            Expr::FnValue(name) => {
                let unit = self.unit(name)?;
                self.g.symbol(Symbol::Value(unit))
            }
            Expr::InnerValue(i) => {
                let unit = self.inner(*i)?;
                self.g.symbol(Symbol::Value(unit))
            }
            Expr::InnerCode(i) => {
                let unit = self.inner(*i)?;
                self.g.symbol(Symbol::Code(unit))
            }
            Expr::Text(t) => self.g.symbol(Symbol::Text(t.clone())),
            Expr::Data(cell) => self.g.symbol(Symbol::Data((**cell).clone())),
            Expr::Table(name) => self.g.symbol(Symbol::Table(name.clone())),
            Expr::Site => {
                let unit = self.body_()?.unit;
                self.g.symbol(Symbol::Site(unit))
            }
            Expr::Addr(..) | Expr::Elem { .. } => {
                let at = self.spot(e)?;
                self.address(at)
            }
            Expr::Load(at, offset) => {
                let at = self.spot(at)?;
                self.load(Op::Load(at.offset + offset), at)
            }
            Expr::LoadByte(at, offset) => {
                let at = self.spot(at)?;
                self.load(Op::LoadByte(at.offset + offset), at)
            }
            Expr::Len(list) => {
                let list = self.value(list)?;
                self.length(list)
            }
            Expr::Byte { base, index, line } => {
                let (list, i) = (self.value(base)?, self.value(index)?);
                let guard = self.in_range(list, i, *line)?;
                let sum = self.bin(Bin::Add, list, i);
                let at = Spot {
                    guard,
                    ..self.split(sum)
                };
                self.load(Op::LoadByte(at.offset + 8), at)
            }
            Expr::Un(op, x) => {
                let x = self.value(x)?;
                self.pure(Op::Un(*op), [x, NONE, NONE])
            }
            Expr::Bin(op, l, r) => {
                let (a, b) = (self.value(l)?, self.value(r)?);
                self.bin(*op, a, b)
            }
            Expr::Div {
                remainder,
                signed,
                lhs,
                rhs,
                line,
            } => {
                let (a, b) = (self.value(lhs)?, self.value(rhs)?);
                let guard = match self.g.constant(b) {
                    Some(c) if c != 0 => NONE,
                    _ => {
                        let fault = self.fault(*line)?;
                        self.check(Op::NotZero(0), b, NONE, fault)
                    }
                };
                let op = Op::Div {
                    remainder: *remainder,
                    signed: *signed,
                    is_small: false,
                };
                self.pure(op, [a, b, guard])
            }
            Expr::All(l, r) | Expr::Any(l, r) => self.both(e, l, r)?,
            Expr::Call(callee, args) => self.call(callee, args)?,
        })
    }

    fn unit(&self, name: &str) -> Res<u32> {
        let found = self.units.find(name);
        found.ok_or_else(|| format!("internal error: no function `{name}`"))
    }

    fn inner(&mut self, i: usize) -> Res<u32> {
        let unit = self.body_()?.unit;
        Ok(self.units.all[unit as usize].inner[i])
    }

    /// Checks an index of a list. Gives the check, or nothing when it cannot fail.
    fn in_range(&mut self, list: Val, i: Val, line: u32) -> Res<Val> {
        let len = self.length(list);
        if let (Some(i), Some(len)) = (self.g.constant(i), self.g.constant(len)) {
            if (0..len).contains(&i) {
                return Ok(NONE);
            }
        }
        let fault = self.fault(line)?;
        Ok(self.check(Op::InRange(0), i, len, fault))
    }

    /// Works out an address, without what can be part of an instruction that uses it.
    fn spot(&mut self, e: &'a Expr) -> Res<Spot> {
        match e {
            Expr::Elem {
                base,
                index,
                stride,
                line,
            } => {
                let (list, i) = (self.value(base)?, self.value(index)?);
                let guard = self.in_range(list, i, *line)?;
                let words = self.number(i64::from(*stride));
                let i = self.bin(Bin::Mul, i, words);
                let at = self.pure(Op::Scaled(8), [list, i, NONE]);
                let at = self.split(at);
                Ok(Spot {
                    base: at.base,
                    offset: at.offset + 8,
                    guard,
                })
            }
            Expr::Addr(l, offset) => {
                let vars = self.body_()?.vars;
                Ok(Spot {
                    base: self.vars[vars + l],
                    offset: *offset,
                    guard: NONE,
                })
            }
            _ => {
                let v = self.value(e)?;
                Ok(self.split(v))
            }
        }
    }

    /// An address without the constant that is added to it.
    pub(super) fn split(&mut self, v: Val) -> Spot {
        let guard = self.guards.get(&v).copied().unwrap_or(NONE);
        let mut spot = Spot {
            base: v,
            offset: 0,
            guard,
        };
        match self.g.op(v) {
            Op::Frame(frame, offset) => {
                spot.base = self.g.free(Op::Frame(frame, 0));
                spot.offset = offset;
            }
            Op::Bin(Bin::Add) => {
                let [a, b, _] = self.g.args(v);
                // Far from the largest offset, so that what is added later fits as well.
                let near = |c: i64| i32::try_from(c).ok().filter(|c| c.abs() < 1 << 29);
                if let Some(c) = self.g.constant(b).and_then(near) {
                    spot.base = a;
                    spot.offset = c;
                    if guard == NONE {
                        spot.guard = self.guards.get(&a).copied().unwrap_or(NONE);
                    }
                }
            }
            _ => {}
        }
        spot
    }

    /// The address as a value.
    pub(super) fn address(&mut self, at: Spot) -> Val {
        let v = match self.g.op(at.base) {
            Op::Frame(frame, first) => self.g.free(Op::Frame(frame, first + at.offset)),
            _ => {
                let by = self.number(i64::from(at.offset));
                self.bin(Bin::Add, at.base, by)
            }
        };
        if at.guard != NONE {
            self.guards.insert(v, at.guard);
            if matches!(self.g.op(at.base), Op::Scaled(_)) {
                self.guards.insert(at.base, at.guard);
            }
        }
        v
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
