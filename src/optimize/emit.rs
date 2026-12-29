//! Machine code for the graph of a function, when every value has its place.
//!
//! The conventions are those of `codegen.rs`, so both kinds of code can call each other, but
//! for the frame: everything in it is found from the stack pointer, which stays where it is
//! between the start of a function and its end. The words for the arguments of calls come
//! first, then the values without a register, then the blocks.

use super::fold::{is_comparison, swapped};
use super::graph::{Blk, End, Graph, Op, Symbol, Target, Val, NONE};
use super::registers::{Loc, Places, SPOILED};
use super::select::{takes_points, Shape};
use super::units::Units;

mod divide;

use crate::asm::forms::{Place, Point, Source, Xmm};
use crate::asm::{self, Alu, Asm, Cc, Label, Mem, Reg, Reloc, Sse};
use crate::codegen::{
    alu_of, int_condition, push_text, register_args, shift_of, sse_of, take_stack, Data, FnCode,
    Record, DIVIDE_ERROR, INDEX_ERROR, MAX_FRAME_SLOTS,
};
use crate::ir::{Bin, Cell, Un};
use crate::link::FOREIGN;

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
    for size in &g.frames {
        frames.push(8 * words.min(MAX_FRAME_SLOTS) as i32);
        words += *size as usize;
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
        foreign: e.foreign,
        functions: Vec::new(),
        tables: Vec::new(),
        file: own.file,
        line: own.line,
    })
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

    // ---- moves --------------------------------------------------------------

    fn mov(&mut self, to: Loc, from: Loc) {
        match (to, from) {
            _ if to == from => {}
            (Loc::Nowhere, _) | (_, Loc::Nowhere) => {}
            (Loc::Reg(to), Loc::Reg(from)) => self.a.mov_rr(to, from),
            (Loc::Reg(to), Loc::Point(from)) => self.a.word_of(to, from),
            (Loc::Reg(to), Loc::Slot(n)) => self.a.get(to, self.slot(n)),
            (Loc::Point(to), Loc::Reg(from)) => self.a.point_of(to, from),
            (Loc::Point(to), Loc::Point(from)) => self.a.move_point(to, from),
            (Loc::Point(to), Loc::Slot(n)) => self.a.get_point(to, self.slot(n)),
            (Loc::Slot(n), Loc::Reg(from)) => self.a.put(self.slot(n), from),
            (Loc::Slot(n), Loc::Point(from)) => self.a.put_point(self.slot(n), from),
            (Loc::Slot(n), Loc::Slot(m)) => {
                self.a.get(WORK, self.slot(m));
                self.a.put(self.slot(n), WORK);
            }
        }
    }

    /// Moves everything at once: no value is lost because another one takes its place.
    fn move_all(&mut self, mut moves: Vec<(Loc, Loc)>) {
        moves.retain(|(to, from)| to != from && *to != Loc::Nowhere);
        while !moves.is_empty() {
            let free = (0..moves.len()).find(|i| {
                let to = moves[*i].0;
                !moves.iter().any(|(_, from)| *from == to)
            });
            if let Some(i) = free {
                let (to, from) = moves.swap_remove(i);
                self.mov(to, from);
                continue;
            }
            // They go round in a circle, which is cut open.
            let from = moves[0].1;
            let kept = match from {
                Loc::Point(_) => Loc::Point(OTHER_POINT),
                _ => Loc::Reg(OTHER),
            };
            self.mov(kept, from);
            moves
                .iter_mut()
                .filter(|m| m.1 == from)
                .for_each(|m| m.1 = kept);
        }
    }

    /// The same for values, some of which are nowhere yet.
    fn choose(&mut self, moves: Vec<(Loc, Val)>) {
        let is_free = |v: Val| self.g.op(v).is_free();
        let (free, held): (Vec<_>, Vec<_>) = moves.into_iter().partition(|(_, v)| is_free(*v));
        let held = held.into_iter();
        self.move_all(
            held.map(|(to, v)| (to, self.places.of[v as usize]))
                .collect(),
        );
        for (to, v) in free {
            match to {
                Loc::Nowhere => {}
                Loc::Reg(r) => self.free_to(r, v),
                Loc::Point(x) => {
                    let from = self.point(v, x);
                    self.a.move_point(x, from);
                }
                Loc::Slot(n) => {
                    let at = self.slot(n);
                    self.put_word(at, v);
                }
            }
        }
    }

    /// Works out a constant or an address.
    fn free_to(&mut self, to: Reg, v: Val) {
        match self.g.op(v) {
            Op::Const(c) => self.a.mov_imm(to, c),
            Op::Frame(frame, offset) => {
                let at = self.frames[frame as usize] + offset;
                self.a.lea_mem(to, Mem::at(Reg::Rsp, at));
            }
            Op::Symbol(i) => {
                let target = self.symbol(i);
                self.a.lea_target(to, target);
            }
            _ => {}
        }
    }

    fn symbol(&mut self, i: u32) -> asm::Target {
        let units = self.units;
        let name = |unit: u32| units.all[unit as usize].func.symbol.clone();
        match &self.g.symbols[i as usize] {
            Symbol::Text(t) => asm::Target::Data(self.data.text_object(t)),
            Symbol::Data(cell) => asm::Target::Data(self.data.object(cell)),
            Symbol::Table(name) => {
                if name.starts_with(FOREIGN) && !self.foreign.contains(name) {
                    self.foreign.push(name.clone());
                }
                asm::Target::Table(name.clone())
            }
            Symbol::Site(unit) => asm::Target::Data(self.record(*unit)),
            Symbol::Code(unit) => asm::Target::Func(name(*unit)),
            Symbol::Value(unit) => {
                let name = name(*unit);
                if !self.values.contains(&name) {
                    self.values.push(name.clone());
                }
                asm::Target::Value(name)
            }
            Symbol::Heap => asm::Target::Bss(0),
        }
    }

    /// Where the record of a function is in the data.
    fn record(&mut self, unit: u32) -> usize {
        if let Some((_, at)) = self.records.iter().find(|r| r.0 == unit) {
            return *at;
        }
        let data = &mut self.data.bytes;
        let at = data.len();
        data.extend_from_slice(&[0; 16]);
        push_text(data, &self.units.all[unit as usize].func.title);
        self.records.push((unit, at));
        at
    }

    // ---- operands -----------------------------------------------------------

    /// The value in a register: its own, or `spare`.
    fn word(&mut self, v: Val, spare: Reg) -> Reg {
        if self.shape.folded[v as usize] {
            let at = self.folded_place(v);
            self.a.get(spare, at);
            return spare;
        }
        if self.g.op(v).is_free() {
            self.free_to(spare, v);
            return spare;
        }
        match self.places.of[v as usize] {
            Loc::Reg(r) => r,
            from => {
                self.mov(Loc::Reg(spare), from);
                spare
            }
        }
    }

    fn word_to(&mut self, to: Reg, v: Val) {
        let from = self.word(v, to);
        if from != to {
            self.a.mov_rr(to, from);
        }
    }

    /// The place a value that is part of an instruction is loaded from.
    fn folded_place(&mut self, v: Val) -> Place {
        let offset = match self.g.op(v) {
            Op::Load(offset) => offset,
            _ => 0,
        };
        self.place(self.g.args(v)[0], offset)
    }

    /// An address as part of an instruction. May work in `SPARE` and `OTHER`.
    fn place(&mut self, base: Val, offset: i32) -> Place {
        match self.g.op(base) {
            Op::Frame(frame, first) => {
                let at = self.frames[frame as usize] + first + offset;
                Place::Mem(Mem::at(Reg::Rsp, at))
            }
            Op::Symbol(i) => {
                let far = match self.symbol(i) {
                    asm::Target::Data(at) => at
                        .checked_add_signed(offset as isize)
                        .map(asm::Target::Data),
                    asm::Target::Bss(at) => {
                        at.checked_add_signed(offset as isize).map(asm::Target::Bss)
                    }
                    asm::Target::Table(name) if offset == 0 => Some(asm::Target::Table(name)),
                    _ => None,
                };
                match far {
                    Some(target) => Place::Far(target),
                    None => {
                        self.free_to(SPARE, base);
                        Place::Mem(Mem::at(SPARE, offset))
                    }
                }
            }
            op if self.shape.folded[base as usize] => {
                let [a, b, _] = self.g.args(base);
                let scale = match op {
                    Op::Scaled(scale) => scale,
                    _ => 1,
                };
                let (base, disp) = match self.g.op(a) {
                    Op::Frame(frame, first) => {
                        (Reg::Rsp, self.frames[frame as usize] + first + offset)
                    }
                    _ => (self.word(a, SPARE), offset),
                };
                let index = self.word(b, OTHER);
                Place::Mem(Mem {
                    base,
                    index: Some((index, scale)),
                    disp,
                })
            }
            _ => {
                let base = self.word(base, SPARE);
                Place::Mem(Mem::at(base, offset))
            }
        }
    }

    /// The second operand of an operation on whole numbers. May work in `SPARE` and `OTHER`.
    fn source(&mut self, v: Val) -> Source {
        if self.shape.folded[v as usize] {
            return Source::Place(self.folded_place(v));
        }
        if let Some(c) = self.g.constant(v).and_then(|c| i32::try_from(c).ok()) {
            return Source::Imm(c);
        }
        match self.places.of[v as usize] {
            Loc::Slot(n) => Source::Place(self.slot(n)),
            _ => Source::Reg(self.word(v, SPARE)),
        }
    }

    /// The value in a register for numbers with a point: its own, or `spare`.
    fn point(&mut self, v: Val, spare: Xmm) -> Xmm {
        match self.point_source(v, spare) {
            Point::Xmm(x) => x,
            Point::Place(_) if self.g.constant(v) == Some(0) => {
                self.a.xor_points(spare, spare);
                spare
            }
            Point::Place(at) => {
                self.a.get_point(spare, at);
                spare
            }
        }
    }

    fn point_source(&mut self, v: Val, spare: Xmm) -> Point {
        if self.shape.folded[v as usize] {
            return Point::Place(self.folded_place(v));
        }
        if let Some(c) = self.g.constant(v) {
            let at = self.data.object(&Cell::Word(c));
            return Point::Place(Place::Far(asm::Target::Data(at)));
        }
        match self.places.of[v as usize] {
            Loc::Point(x) => Point::Xmm(x),
            Loc::Slot(n) => Point::Place(self.slot(n)),
            _ => {
                let r = self.word(v, WORK);
                self.a.point_of(spare, r);
                Point::Xmm(spare)
            }
        }
    }

    /// Where an instruction leaves its result before `give`.
    fn result(&self, v: Val) -> Reg {
        match self.places.of[v as usize] {
            Loc::Reg(r) => r,
            _ => WORK,
        }
    }

    fn give(&mut self, v: Val, from: Reg) {
        self.mov(self.places.of[v as usize], Loc::Reg(from));
    }

    fn point_result(&self, v: Val) -> Xmm {
        match self.places.of[v as usize] {
            Loc::Point(x) => x,
            _ => POINT,
        }
    }

    fn give_point(&mut self, v: Val, from: Xmm) {
        self.mov(self.places.of[v as usize], Loc::Point(from));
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

    // ---- comparisons and checks ---------------------------------------------

    /// How to find out whether a value is true.
    fn answer(&mut self, v: Val) -> Answer {
        if let (true, Op::Bin(op)) = (self.shape.folded[v as usize], self.g.op(v)) {
            let [a, b, _] = self.g.args(v);
            return self.compare(op, a, b);
        }
        let r = self.word(v, WORK);
        self.a.test(r, r);
        Answer::When(Cc::Ne)
    }

    fn compare(&mut self, op: Bin, a: Val, b: Val) -> Answer {
        if takes_points(op) {
            return self.compare_points(op, a, b);
        }
        if self.shape.folded[a as usize] && !matches!(self.g.op(a), Op::Load(_) | Op::Len) {
            // Only whether some of its bits are set.
            let [n, mask, _] = self.g.args(a);
            let first = self.word(n, WORK);
            match (self.g.op(a), self.source(mask)) {
                (Op::Div { .. }, Source::Imm(c)) => self.a.test_imm(first, c - 1),
                (_, Source::Imm(c)) => self.a.test_imm(first, c),
                _ => {
                    let mask = self.word(mask, SPARE);
                    self.a.test(first, mask);
                }
            }
            return Answer::When(int_condition(op).unwrap_or(Cc::Ne));
        }
        let in_memory = |e: &Self, v: Val| {
            let is_slot = matches!(e.places.of[v as usize], Loc::Slot(_));
            e.shape.folded[v as usize] || is_slot && !e.g.op(v).is_free()
        };
        let when = |op: Bin| Answer::When(int_condition(op).unwrap_or(Cc::Ne));
        if in_memory(self, a) && !in_memory(self, b) {
            if let Source::Place(at) = self.source(a) {
                match (self.g.constant(b).map(i32::try_from), &at) {
                    (Some(Ok(c)), Place::Mem(m)) => self.a.cmp_mem_imm(*m, c),
                    _ => {
                        let other = self.word(b, WORK);
                        self.a.cmp_place(at, other);
                    }
                }
                return when(op);
            }
        }
        let first = self.word(a, WORK);
        let source = self.source(b);
        self.a.alu(Alu::Cmp, first, source);
        when(op)
    }

    /// "Above" is false when one side is no number, so the operands change places for "less".
    fn compare_points(&mut self, op: Bin, a: Val, b: Val) -> Answer {
        let (a, b, answer) = match op {
            Bin::FGt => (a, b, Answer::When(Cc::A)),
            Bin::FGe => (a, b, Answer::When(Cc::Ae)),
            Bin::FLt => (b, a, Answer::When(Cc::A)),
            Bin::FLe => (b, a, Answer::When(Cc::Ae)),
            _ if self.shape.folded[a as usize] => (b, a, Answer::Same(op == Bin::FEq)),
            _ => (a, b, Answer::Same(op == Bin::FEq)),
        };
        let first = self.point(a, POINT);
        let source = self.point_source(b, OTHER_POINT);
        self.a.compare_points(first, source);
        answer
    }

    fn in_range(&mut self, v: Val, i: Val, len: Val) {
        let at = self.a.new_label();
        self.cold.push(Cold { at, check: v });
        let index = self.g.constant(i).and_then(|c| i32::try_from(c).ok());
        if let (Some(index), None) = (index, self.g.constant(len)) {
            match self.source(len) {
                Source::Place(Place::Mem(m)) => self.a.cmp_mem_imm(m, index),
                Source::Reg(r) => self.a.alu(Alu::Cmp, r, Source::Imm(index)),
                _ => {
                    self.word_to(WORK, len);
                    self.a.alu(Alu::Cmp, WORK, Source::Imm(index));
                }
            }
            self.a.jcc(Cc::Be, at);
            return;
        }
        let first = self.word(i, WORK);
        let source = self.source(len);
        self.a.alu(Alu::Cmp, first, source);
        self.a.jcc(Cc::Ae, at);
    }

    /// The code behind the function: what each check that fails hands to the function that
    /// reports it. What they have in common is there once for each function they were written in.
    fn cold_code(&mut self) {
        let mut shared: Vec<(bool, Val, Label)> = Vec::new();
        for Cold { at, check } in std::mem::take(&mut self.cold) {
            self.a.bind(at);
            let Some(fault) = self.g.fault(check) else {
                continue;
            };
            let [i, len, _] = self.g.args(check);
            let is_index = matches!(self.g.op(check), Op::InRange(_));
            let mut held = Vec::new();
            let mut free = Vec::new();
            let mut hand = |e: &mut Self, to: Reg, v: Val| {
                if e.shape.folded[v as usize] {
                    let at = e.folded_place(v);
                    e.a.get(WORK, at);
                    held.push((Loc::Reg(to), Loc::Reg(WORK)));
                } else if e.g.op(v).is_free() {
                    free.push((to, v));
                } else {
                    held.push((Loc::Reg(to), e.places.of[v as usize]));
                }
            };
            let (line, site) = if is_index {
                hand(self, Reg::Rdi, i);
                hand(self, Reg::Rsi, len);
                (Reg::R8, Reg::R9)
            } else {
                (Reg::Rdi, Reg::Rsi)
            };
            hand(self, line, fault.line);
            let is_known = self.g.op(fault.site).is_free();
            if !is_known {
                hand(self, site, fault.site);
            }
            self.move_all(held);
            for (to, v) in free {
                self.free_to(to, v);
            }
            let known = if is_known { fault.site } else { NONE };
            let same = |s: &&(bool, Val, Label)| (s.0, s.1) == (is_index, known);
            if let Some((.., label)) = shared.iter().find(same) {
                self.a.jmp(*label);
                continue;
            }
            let label = self.a.new_label();
            self.a.bind(label);
            shared.push((is_index, known, label));
            if is_known {
                self.free_to(site, fault.site);
            }
            self.a
                .call_func(if is_index { INDEX_ERROR } else { DIVIDE_ERROR });
        }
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
        let saved = places.saved.iter().find(|(call, _)| *call == v);
        let saved: &[Loc] = saved.map_or(&[], |(_, all)| all);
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
            Target::System => self.a.call_func(crate::pe::CALL),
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
