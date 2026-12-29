//! Machine code for the graph of a function, when every value has its place.
//!
//! The conventions are those of `codegen.rs`, so both kinds of code can call each other, but
//! for the frame: everything in it is found from the stack pointer, which stays where it is
//! between the start of a function and its end. The words for the arguments of calls come
//! first, then the values without a register, then the blocks.

use super::fold::{is_comparison, swapped};
use super::graph::{Blk, End, Graph, Op, Target, Val, NONE};
use super::registers::{Loc, Places, SPOILED};
use super::select::Shape;
use super::units::Units;

mod checks;
mod divide;
mod operands;

use crate::asm::forms::{Place, Point, Source, Xmm};
use crate::asm::{self, Alu, Asm, Cc, Label, Mem, Reg, Reloc, Rt, Sse};
use crate::codegen::{
    alu_of, register_args, shift_of, sse_of, take_stack, Data, FnCode, Record, MAX_FRAME_SLOTS,
};
use crate::ir::{Bin, Un};

/// The registers instructions work in: for what is worked out, and for two parts of an
/// address or the operand of a shift or a division.
const WORK: Reg = Reg::Rax;
const SPARE: Reg = Reg::Rcx;
const OTHER: Reg = Reg::Rdx;
/// The same for numbers with a point.
const POINT: Xmm = 0;
const OTHER_POINT: Xmm = 1;

/// How the result of a comparison is found out.
enum Answer {
    When(Cc),
    /// Two numbers with a point are the same, or for `false` they are not.
    Same(bool),
}

/// The code for a check that failed, which stands behind the function.
struct Cold {
    at: Label,
    check: Val,
}

pub(super) struct Emit<'a> {
    a: Asm,
    g: &'a Graph,
    shape: &'a Shape,
    places: &'a Places,
    units: &'a Units,
    data: Data,
    /// The start of each block of the frame, and of the words for values.
    frames: Vec<i32>,
    slots: i32,
    /// All that is taken off the stack pointer.
    frame: i32,
    labels: Vec<Label>,
    cold: Vec<Cold>,
    values: Vec<String>,
    /// The functions of other libraries that are read from the table of imports.
    foreign: Vec<String>,
    /// Where the records of functions are in the data.
    records: Vec<(u32, usize)>,
}

type Res<X> = Result<X, String>;

/// The code of unit `unit`.
pub(super) fn emit(
    g: &Graph,
    shape: &Shape,
    places: &Places,
    units: &Units,
    unit: u32,
) -> Res<FnCode> {
    let on_stack = g.calls.iter().map(|(target, args)| {
        let words = args.len() - usize::from(target.has_value());
        let in_registers = register_args(words) && !matches!(target, Target::Runtime(_));
        if in_registers {
            0
        } else {
            words
        }
    });
    let slots = on_stack.max().unwrap_or(0);
    let saved = places.saved.iter().map(|(_, all)| all.len()).max();
    let kept = places.slots as usize + places.kept_points.len();
    let mut words = slots + kept + saved.unwrap_or(0);
    let mut frames = Vec::with_capacity(g.frames.len());
    for (size, is_used) in g.frames.iter().zip(used_frames(g, shape)) {
        frames.push(8 * words.min(MAX_FRAME_SLOTS) as i32);
        words += if is_used { *size as usize } else { 0 };
    }
    let own = &units.all[unit as usize];
    if words > MAX_FRAME_SLOTS {
        return Err(crate::codegen::too_much_stack(&own.func.symbol, words));
    }
    let mut a = Asm::new();
    let labels = g.blocks.iter().map(|_| a.new_label()).collect();
    let mut e = Emit {
        a,
        g,
        shape,
        places,
        units,
        data: Data::default(),
        frames,
        slots: 8 * slots as i32,
        frame: 8 * words as i32,
        labels,
        cold: Vec::new(),
        values: Vec::new(),
        foreign: Vec::new(),
        records: Vec::new(),
    };
    e.enter();
    e.blocks()?;
    e.cold_code();
    let (code, relocs) = e.a.finish_short()?;
    let records = e.records.iter().map(|(unit, at)| {
        let unit = &units.all[*unit as usize];
        Record {
            at: *at,
            file: unit.file,
            line: unit.line,
        }
    });
    Ok(FnCode {
        name: own.func.symbol.clone(),
        code,
        relocs,
        records: records.collect(),
        data: e.data.bytes,
        pointers: e.data.pointers,
        needs: Vec::new(),
        site: None,
        table: None,
        values: e.values,
        entries: Vec::new(),
        doors: Vec::new(),
        knows_threads: own.func.knows_threads,
        lambdas: Vec::new(),
        foreign: e.foreign,
        functions: Vec::new(),
        tables: Vec::new(),
        file: own.file,
        line: own.line,
    })
}

/// Which blocks of the frame are still in memory.
fn used_frames(g: &Graph, shape: &Shape) -> Vec<bool> {
    let mut is_used = vec![false; g.frames.len()];
    let mut note = |v: Val| {
        if let Op::Frame(frame, _) = g.op(v) {
            is_used[frame as usize] = true;
        }
    };
    for b in &shape.order {
        for v in &g.blocks[*b as usize].insts {
            g.reads(*v, &mut note);
        }
        let last = g.end_reads(*b);
        if last != NONE {
            note(last);
        }
    }
    is_used
}

fn mentions(at: &Place, r: Reg) -> bool {
    match at {
        Place::Mem(m) => m.base == r || m.index.is_some_and(|(i, _)| i == r),
        Place::Far(_) => false,
    }
}

impl Emit<'_> {
    // ---- the frame ----------------------------------------------------------

    fn slot(&self, n: u32) -> Place {
        Place::Mem(Mem::at(Reg::Rsp, self.slots + 8 * n as i32))
    }

    fn enter(&mut self) {
        for r in &self.places.kept {
            self.a.push(*r);
        }
        take_stack(&mut self.a, self.frame as usize);
        for (i, x) in self.places.kept_points.iter().enumerate() {
            self.a
                .put_point(self.slot(self.places.slots + i as u32), *x);
        }
        let in_registers = register_args(self.g.params);
        let mut moves = Vec::new();
        let mut loads = Vec::new();
        for v in &self.g.blocks[0].insts {
            let to = self.places.of[*v as usize];
            match self.g.op(*v) {
                Op::Param(i) if in_registers => moves.push((to, Loc::Reg(SPOILED[i as usize]))),
                Op::Param(i) => loads.push((to, i)),
                Op::Env => moves.push((to, Loc::Reg(Reg::R10))),
                _ => {}
            }
        }
        self.move_all(moves);
        // Above the frame are the registers to give back and the address to return to.
        let above = self.frame + 8 * self.places.kept.len() as i32 + 8;
        for (to, i) in loads {
            let at = Place::Mem(Mem::at(Reg::Rsp, above + 8 * i as i32));
            match to {
                Loc::Nowhere => {}
                Loc::Reg(r) => self.a.get(r, at),
                Loc::Point(x) => self.a.get_point(x, at),
                Loc::Slot(n) => {
                    self.a.get(WORK, at);
                    self.a.put(self.slot(n), WORK);
                }
            }
        }
    }

    fn leave(&mut self) {
        for (i, x) in self.places.kept_points.iter().enumerate() {
            self.a
                .get_point(*x, self.slot(self.places.slots + i as u32));
        }
        if self.frame > 0 {
            self.a.add_rsp(self.frame);
        }
        for r in self.places.kept.iter().rev() {
            self.a.pop_reg(*r);
        }
        self.a.ret();
    }

    // ---- blocks -------------------------------------------------------------

    /// What a jump from `b` to `to` has to move.
    fn choices(&self, b: Blk, to: Blk) -> Vec<(Loc, Val)> {
        let block = &self.g.blocks[to as usize];
        let Some(way) = block.preds.iter().position(|p| *p == b) else {
            return Vec::new();
        };
        let phis = block.insts.iter().map_while(|v| match self.g.op(*v) {
            Op::Phi(i) => Some((*v, self.g.phis[i as usize][way])),
            _ => None,
        });
        phis.map(|(v, a)| (self.places.of[v as usize], a))
            .filter(|(to, a)| {
                let from = self.places.of[*a as usize];
                let stays = *to == from && !self.g.op(*a).is_free();
                *to != Loc::Nowhere && !stays && self.g.op(*a) != Op::Undef
            })
            .collect()
    }

    /// Where a block without any code leads.
    fn is_empty(&self, b: Blk) -> Option<Blk> {
        let block = &self.g.blocks[b as usize];
        let End::Jump(to) = block.end else {
            return None;
        };
        let nothing =
            |v: &Val| matches!(self.g.op(*v), Op::Phi(_)) || self.shape.folded[*v as usize];
        let is_empty = b != 0 && block.insts.iter().all(nothing);
        (is_empty && self.choices(b, to).is_empty()).then_some(to)
    }

    fn blocks(&mut self) -> Res<()> {
        // Where a jump to each block really goes.
        let mut real: Vec<Blk> = (0..self.g.blocks.len() as Blk).collect();
        for b in &self.shape.order {
            let mut to = *b;
            // An endless loop without code leads to itself.
            for _ in 0..self.shape.order.len() {
                match self.is_empty(to) {
                    Some(next) => to = next,
                    None => break,
                }
                if to == *b {
                    break;
                }
            }
            real[*b as usize] = to;
        }
        let shown = |b: &&Blk| real[**b as usize] == **b;
        let order: Vec<Blk> = self.shape.order.iter().filter(shown).copied().collect();
        for (i, b) in order.iter().enumerate() {
            self.a.bind(self.labels[*b as usize]);
            for v in &self.g.blocks[*b as usize].insts {
                if !self.shape.folded[*v as usize] {
                    self.inst(*v)?;
                }
            }
            let next = order.get(i + 1).copied().unwrap_or(NONE);
            match self.g.blocks[*b as usize].end {
                End::Jump(to) => {
                    let moves = self.choices(*b, to);
                    self.choose(moves);
                    self.jump(real[to as usize], next);
                }
                End::Branch { cond, yes, no } => {
                    let (yes, no) = (real[yes as usize], real[no as usize]);
                    if yes == no {
                        self.jump(yes, next);
                    } else {
                        let answer = self.answer(cond);
                        self.branch(&answer, yes, no, next);
                    }
                }
                End::Return(v) => {
                    if v != NONE {
                        self.word_to(WORK, v);
                    }
                    self.leave();
                }
                End::Never => {}
            }
        }
        Ok(())
    }

    fn jump(&mut self, to: Blk, next: Blk) {
        if to != next {
            self.a.jmp(self.labels[to as usize]);
        }
    }

    fn branch(&mut self, answer: &Answer, yes: Blk, no: Blk, next: Blk) {
        let label = |b: Blk| self.labels[b as usize];
        match answer {
            Answer::When(cc) if yes == next => self.a.jcc(cc.negate(), label(no)),
            Answer::When(cc) => {
                self.a.jcc(*cc, label(yes));
                self.jump(no, next);
            }
            Answer::Same(false) => self.branch(&Answer::Same(true), no, yes, next),
            Answer::Same(true) => {
                self.a.jump_unordered(label(no));
                if yes == next {
                    self.a.jcc(Cc::Ne, label(no));
                } else {
                    self.a.jcc(Cc::E, label(yes));
                    self.jump(no, next);
                }
            }
        }
    }

    // ---- instructions -------------------------------------------------------

    fn inst(&mut self, v: Val) -> Res<()> {
        let [a, b, c] = self.g.args(v);
        match self.g.op(v) {
            Op::Phi(_) | Op::Param(_) | Op::Env => {}
            Op::Undef | Op::Const(_) | Op::Symbol(_) | Op::Frame(..) => {
                return Err("internal error: a constant in a block".to_string());
            }
            Op::Bin(op) => self.bin(v, op, a, b),
            Op::Un(op) => self.un(v, op, a),
            Op::Scaled(scale) => {
                let d = self.result(v);
                let (base, disp) = match self.g.op(a) {
                    Op::Frame(frame, first) => (Reg::Rsp, self.frames[frame as usize] + first),
                    _ => (self.word(a, SPARE), 0),
                };
                let index = Some((self.word(b, OTHER), scale));
                self.a.lea_mem(d, Mem { base, index, disp });
                self.give(v, d);
            }
            Op::Div {
                remainder,
                is_small: true,
                ..
            } => self.divide_small(v, a, b, remainder),
            Op::Div {
                remainder, signed, ..
            } => self.divide(v, a, b, remainder, signed),
            Op::Select => {
                // Moves leave the answer as it is.
                let Answer::When(cc) = self.answer(a) else {
                    return Err("internal error: a choice with two conditions".to_string());
                };
                let yes = self.word(b, SPARE);
                let d = self.result(v);
                if d == yes {
                    let no = self.word(c, WORK);
                    self.a.mov_if(cc.negate(), d, no);
                } else {
                    self.word_to(d, c);
                    self.a.mov_if(cc, d, yes);
                }
                self.give(v, d);
            }
            Op::Load(_) | Op::Len => {
                let at = self.folded_place(v);
                if self.shape.floats[v as usize] {
                    let d = self.point_result(v);
                    self.a.get_point(d, at);
                    self.give_point(v, d);
                } else {
                    let d = self.result(v);
                    self.a.get(d, at);
                    self.give(v, d);
                }
            }
            Op::LoadByte(offset) => {
                let at = self.place(a, offset);
                let d = self.result(v);
                self.a.get_byte(d, at);
                self.give(v, d);
            }
            Op::Store(offset) | Op::Poke(offset) => {
                let at = self.place(a, offset);
                self.put_word(at, b);
            }
            Op::StoreByte(offset) => {
                let at = self.place(a, offset);
                let r = self.word(b, WORK);
                self.a.put_byte(at, r);
            }
            Op::Fill { count, step } => {
                self.word_to(WORK, b);
                self.word_to(OTHER, a);
                self.a.mov_imm(SPARE, i64::from(count));
                let top = self.a.new_label();
                self.a.bind(top);
                self.a.put(Place::Mem(Mem::at(OTHER, 0)), WORK);
                self.a.alu(Alu::Add, OTHER, Source::Imm(step));
                self.a.alu(Alu::Sub, SPARE, Source::Imm(1));
                self.a.jcc(Cc::Ne, top);
            }
            Op::InRange(_) => self.in_range(v, a, b),
            Op::NotZero(_) => {
                let at = self.a.new_label();
                self.cold.push(Cold { at, check: v });
                match self.g.constant(a) {
                    Some(0) => self.a.jmp(at),
                    Some(_) => {}
                    None => {
                        let r = self.word(a, WORK);
                        self.a.test(r, r);
                        self.a.jcc(Cc::E, at);
                    }
                }
            }
            Op::State(os) => {
                let d = self.result(v);
                self.a.load_thread_state(d, os);
                self.give(v, d);
            }
            Op::Atomic(Rt::Divide) => {
                let by = self.word(a, SPARE);
                self.word_to(OTHER, c);
                self.word_to(WORK, b);
                self.a.div_wide(by);
                self.give(v, WORK);
            }
            Op::Atomic(rt) => {
                let at = if a == NONE {
                    SPARE
                } else {
                    self.word(a, SPARE)
                };
                if rt == Rt::Look {
                    let d = self.result(v);
                    self.a.get(d, Place::Mem(Mem::at(at, 0)));
                    self.give(v, d);
                    return Ok(());
                }
                let new = if c == NONE {
                    OTHER
                } else {
                    self.word(c, OTHER)
                };
                if b != NONE {
                    self.word_to(WORK, b);
                }
                self.a.in_place(rt, at, new);
                self.give(v, WORK);
            }
            Op::Call(i) => self.call(v, i)?,
        }
        Ok(())
    }

    /// Stores a word. The value may work in `WORK`.
    fn put_word(&mut self, at: Place, v: Val) {
        if let Some(c) = self.g.constant(v) {
            if let (Ok(c), Place::Mem(m)) = (i32::try_from(c), &at) {
                self.a.store_mem_imm(*m, c);
                return;
            }
        }
        if let (Loc::Point(x), false) = (self.places.of[v as usize], self.g.op(v).is_free()) {
            self.a.put_point(at, x);
            return;
        }
        let r = self.word(v, WORK);
        self.a.put(at, r);
    }

    fn un(&mut self, v: Val, op: Un, a: Val) {
        match op {
            Un::Neg | Un::BitNot | Un::Not => {
                let d = self.result(v);
                self.word_to(d, a);
                match op {
                    Un::Neg => self.a.neg(d),
                    Un::BitNot => self.a.not(d),
                    _ => self.a.alu(Alu::Xor, d, Source::Imm(1)),
                }
                self.give(v, d);
            }
            Un::FNeg => {
                let d = self.point_result(v);
                let from = self.point(a, d);
                self.a.move_point(d, from);
                self.a.mov_imm(WORK, i64::MIN);
                self.a.point_of(OTHER_POINT, WORK);
                self.a.xor_points(d, OTHER_POINT);
                self.give_point(v, d);
            }
            Un::ToFloat => {
                let d = self.point_result(v);
                let from = self.word(a, WORK);
                self.a.point_from(d, from);
                self.give_point(v, d);
            }
            Un::ToInt => {
                let from = self.point_source(a, POINT);
                let d = self.result(v);
                self.a.whole_from(d, from);
                self.give(v, d);
            }
            Un::Sqrt => {
                let from = self.point_source(a, POINT);
                let d = self.point_result(v);
                self.a.root(d, from);
                self.give_point(v, d);
            }
        }
    }

    fn bin(&mut self, v: Val, op: Bin, a: Val, b: Val) {
        if is_comparison(op) {
            let answer = self.compare(op, a, b);
            let d = self.result(v);
            match answer {
                Answer::When(cc) => self.a.flag(cc, d),
                Answer::Same(is_same) => {
                    self.a.flag_same_points(d);
                    if !is_same {
                        self.a.alu(Alu::Xor, d, Source::Imm(1));
                    }
                }
            }
            self.give(v, d);
            return;
        }
        // What is read from memory comes second.
        let (a, b) = match swapped(op) {
            Some(_) if self.shape.folded[a as usize] => (b, a),
            _ => (a, b),
        };
        if let Some(sse) = sse_of(op) {
            return self.point_bin(v, sse, a, b);
        }
        if op == Bin::High {
            let by = self.word(b, SPARE);
            self.word_to(WORK, a);
            self.a.mul_wide(by);
            return self.give(v, OTHER);
        }
        let d = self.result(v);
        if let Some(shift) = shift_of(op) {
            if let Some(by) = self.g.constant(b) {
                self.word_to(d, a);
                self.a.shift(shift, d, (by & 63) as u8);
            } else {
                self.word_to(SPARE, b);
                self.word_to(d, a);
                self.a.shift_cl(shift, d);
            }
        } else {
            self.whole_bin(d, op, a, b);
        }
        self.give(v, d);
    }

    fn whole_bin(&mut self, d: Reg, op: Bin, a: Val, b: Val) {
        let source = self.source(b);
        let held = match self.places.of[a as usize] {
            Loc::Reg(r) if !self.g.op(a).is_free() => Some(r),
            _ => None,
        };
        match (op, &source, held) {
            (Bin::Add, Source::Imm(by), Some(r)) if r != d => {
                return self.a.lea_mem(d, Mem::at(r, *by));
            }
            (Bin::Add, Source::Reg(other), Some(r)) if r != d && *other != d => {
                let index = Some((*other, 1));
                return self.a.lea_mem(
                    d,
                    Mem {
                        base: r,
                        index,
                        disp: 0,
                    },
                );
            }
            (Bin::Mul, Source::Imm(by), Some(r)) => {
                if let 3 | 5 | 9 = by {
                    let index = Some((r, *by as u8 - 1));
                    return self.a.lea_mem(
                        d,
                        Mem {
                            base: r,
                            index,
                            disp: 0,
                        },
                    );
                }
                return self.a.mul_by(d, r, *by);
            }
            // The other way round, `d` already holds an operand.
            (_, Source::Reg(other), Some(r)) if *other == d && r != d && swapped(op).is_some() => {
                return self.apply(op, d, Source::Reg(r));
            }
            _ => {}
        }
        let clashes = match &source {
            Source::Reg(r) => *r == d,
            Source::Place(at) => mentions(at, d),
            Source::Imm(_) => false,
        };
        let work = if clashes && held != Some(d) { WORK } else { d };
        self.word_to(work, a);
        self.apply(op, work, source);
        if work != d {
            self.a.mov_rr(d, work);
        }
    }

    fn apply(&mut self, op: Bin, d: Reg, source: Source) {
        match alu_of(op) {
            Some(alu) => self.a.alu(alu, d, source),
            None => self.a.mul(d, source),
        }
    }

    fn point_bin(&mut self, v: Val, op: Sse, a: Val, b: Val) {
        let d = self.point_result(v);
        let source = self.point_source(b, OTHER_POINT);
        let from = match self.places.of[a as usize] {
            Loc::Point(x) if !self.g.op(a).is_free() => Some(x),
            _ => None,
        };
        let is_other = matches!(source, Point::Xmm(x) if x == d) && from != Some(d);
        match from {
            Some(x) if is_other && matches!(op, Sse::Add | Sse::Mul) => {
                self.a.point(op, d, Point::Xmm(x));
            }
            _ => {
                let work = if is_other { POINT } else { d };
                let from = self.point(a, work);
                self.a.move_point(work, from);
                self.a.point(op, work, source);
                self.a.move_point(d, work);
            }
        }
        self.give_point(v, d);
    }

    // ---- calls --------------------------------------------------------------

    fn call(&mut self, v: Val, i: u32) -> Res<()> {
        let g = self.g;
        let (target, args) = &g.calls[i as usize];
        let count = args.len() - usize::from(target.has_value());
        let (words, value) = args.split_at(count);
        let in_registers = register_args(count) && !matches!(target, Target::Runtime(_));
        let mut moves = Vec::new();
        for (i, a) in words.iter().enumerate() {
            if in_registers {
                moves.push((Loc::Reg(SPOILED[i]), *a));
            } else {
                let at = Place::Mem(Mem::at(Reg::Rsp, 8 * i as i32));
                self.put_word(at, *a);
            }
        }
        moves.extend(value.iter().map(|a| (Loc::Reg(Reg::R10), *a)));
        moves.retain(|(_, a)| g.op(*a) != Op::Undef);
        let places = self.places;
        let saved = places.saved.binary_search_by_key(&v, |(call, _)| *call);
        let saved: &[Loc] = saved.map_or(&[], |at| &places.saved[at].1);
        let first = places.slots + places.kept_points.len() as u32;
        for (i, from) in saved.iter().enumerate() {
            self.mov(Loc::Slot(first + i as u32), *from);
        }
        self.choose(moves);
        match target {
            Target::Unit(unit) | Target::Lambda(unit) => {
                let units = self.units;
                self.a.call_func(&units.all[*unit as usize].func.symbol);
            }
            Target::Runtime(rt) => self.a.call_rt(*rt),
            Target::Routine(name) => self.a.call_func(name),
            Target::Value => self.a.call_at_r10(),
        }
        for (i, to) in saved.iter().enumerate() {
            self.mov(*to, Loc::Slot(first + i as u32));
        }
        self.give(v, WORK);
        Ok(())
    }
}

/// The places in the code of a function that name other functions.
pub(super) fn named(relocs: &[Reloc]) -> impl Iterator<Item = &str> {
    relocs.iter().filter_map(|r| match &r.target {
        asm::Target::Func(name) | asm::Target::Value(name) | asm::Target::Table(name) => {
            Some(name.as_str())
        }
        _ => None,
    })
}
