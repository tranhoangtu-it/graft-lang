//! Conditions and other expressions of a function, and the addresses in them.

use super::{Builder, Res, Spot};
use crate::ir::{Bin, Expr, Un};
use crate::optimize::graph::{Blk, Op, Symbol, Val, NONE};
use crate::optimize::units::is_harmless;

impl<'a> Builder<'a> {
    /// Goes to `yes` or to `no`.
    pub(super) fn jump_if(&mut self, e: &'a Expr, yes: Blk, no: Blk) -> Res<()> {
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

    pub(super) fn decide(&mut self, v: Val, yes: Blk, no: Blk) {
        match self.g.op(v) {
            Op::Const(c) => self.g.jump(self.at, if c != 0 { yes } else { no }),
            Op::Un(Un::Not) => self.g.branch(self.at, self.g.args(v)[0], no, yes),
            _ => self.g.branch(self.at, v, yes, no),
        }
        self.alive = false;
    }

    /// `a && b` and `a || b` as a value of 0 or 1.
    pub(super) fn both(&mut self, e: &'a Expr, l: &'a Expr, r: &'a Expr) -> Res<Val> {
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

    pub(super) fn value(&mut self, e: &'a Expr) -> Res<Val> {
        if !self.alive {
            return Ok(self.g.free(Op::Undef));
        }
        Ok(match e {
            Expr::Const(c) => self.number(*c),
            Expr::Get(l) => {
                let vars = self.own()?.vars;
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
                let unit = self.own()?.unit;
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

    pub(super) fn unit(&self, name: &str) -> Res<u32> {
        let found = self.units.find(name);
        found.ok_or_else(|| format!("internal error: no function `{name}`"))
    }

    pub(super) fn inner(&mut self, i: usize) -> Res<u32> {
        let unit = self.own()?.unit;
        Ok(self.units.all[unit as usize].inner[i])
    }

    /// Checks an index of a list. Gives the check, or nothing when it cannot fail.
    pub(super) fn in_range(&mut self, list: Val, i: Val, line: u32) -> Res<Val> {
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
    pub(super) fn spot(&mut self, e: &'a Expr) -> Res<Spot> {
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
                let vars = self.own()?.vars;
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
    pub(in crate::optimize) fn split(&mut self, v: Val) -> Spot {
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
                let near = |c: i64| i32::try_from(c).ok().filter(|c| c.unsigned_abs() < 1 << 29);
                if let Some(c) = self.g.constant(b).and_then(near) {
                    spot.base = a;
                    spot.offset = c;
                }
            }
            _ => {}
        }
        spot
    }

    /// The address as a value.
    pub(in crate::optimize) fn address(&mut self, at: Spot) -> Val {
        if let Op::Frame(frame, first) = self.g.op(at.base) {
            return self.g.free(Op::Frame(frame, first + at.offset));
        }
        let by = self.number(i64::from(at.offset));
        let mut v = self.bin(Bin::Add, at.base, by);
        if at.guard != NONE && !self.guards.contains_key(&v) {
            if v < at.guard {
                // The same address was there before the check, for someone who does not know
                // of it. This one is only good after it.
                v = self.placed(Op::Bin(Bin::Add), [at.base, by, NONE]);
            }
            self.guards.insert(v, at.guard);
        }
        v
    }
}
