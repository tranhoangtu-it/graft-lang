//! Statements of a function, and the ways its loops and branches take.

use super::{Builder, Res, Round, Spot};
use crate::codegen::points_into_frame;
use crate::ir::{Callee, Expr, Local, Stmt};
use crate::optimize::graph::{End, Loop, Op, Val, NONE};
use crate::optimize::memory::Writes;
use crate::optimize::units::{few_rounds, parts};

/// Fields filled with single stores; longer ones take a loop.
const MAX_STORES: usize = 8;
/// A condition of at most this many parts is worked out before a loop and again after every
/// round, so that the loop has one jump and what is before it only runs if the loop does.
const MAX_CONDITION: usize = 24;

impl<'a> Builder<'a> {
    pub(super) fn block(&mut self, stmts: &'a [Stmt]) -> Res<()> {
        for s in stmts {
            if !self.alive {
                break;
            }
            self.stmt(s)?;
        }
        Ok(())
    }

    pub(super) fn stmt(&mut self, s: &'a Stmt) -> Res<()> {
        match s {
            Stmt::Set(l, e) => {
                let v = self.value(e)?;
                let var = self.own()?.vars + l;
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

    pub(super) fn fill(&mut self, base: Val, offset: i32, count: usize, step: i32, v: Val) {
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

    pub(super) fn return_(&mut self, value: Option<&'a Expr>) -> Res<()> {
        let body = self.own()?;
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
                    self.own()?.again.push((state, words));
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
        let body = self.own()?;
        body.returns.push((state, v));
        body.low = low;
        Ok(())
    }

    pub(super) fn if_(&mut self, cond: &'a Expr, yes: &'a [Stmt], no: &'a [Stmt]) -> Res<()> {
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
    pub(super) fn rounds(&mut self, count: usize, body: &'a [Stmt], next: &'a [Stmt]) -> Res<()> {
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

    pub(super) fn loop_(&mut self, cond: &'a Expr, body: &'a [Stmt], next: &'a [Stmt]) -> Res<()> {
        let vars = self.own()?.vars;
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
        let vars = self.own()?.vars;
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
        self.g.loops.push(Loop { before, first });
        self.undo(mark);
        self.forget(known);
        over.extend(breaks);
        self.meet(over, &[]);
        Ok(())
    }
}
