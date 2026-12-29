//! Where instructions find what they read and leave what they give, and moves from one place
//! to another.

use super::{Emit, OTHER, OTHER_POINT, POINT, SPARE, WORK};
use crate::asm::forms::{Place, Point, Source, Xmm};
use crate::asm::{self, Mem, Reg};
use crate::codegen::push_text;
use crate::ir::Cell;
use crate::link::FOREIGN;
use crate::optimize::graph::{Op, Symbol, Val};
use crate::optimize::registers::Loc;

impl Emit<'_> {
    pub(super) fn mov(&mut self, to: Loc, from: Loc) {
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
    pub(super) fn move_all(&mut self, mut moves: Vec<(Loc, Loc)>) {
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
    pub(super) fn choose(&mut self, moves: Vec<(Loc, Val)>) {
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
    pub(super) fn free_to(&mut self, to: Reg, v: Val) {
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

    pub(super) fn symbol(&mut self, i: u32) -> asm::Target {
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
    pub(super) fn record(&mut self, unit: u32) -> usize {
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
    pub(super) fn word(&mut self, v: Val, spare: Reg) -> Reg {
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

    pub(super) fn word_to(&mut self, to: Reg, v: Val) {
        let from = self.word(v, to);
        if from != to {
            self.a.mov_rr(to, from);
        }
    }

    /// The place a value that is part of an instruction is loaded from.
    pub(super) fn folded_place(&mut self, v: Val) -> Place {
        let offset = match self.g.op(v) {
            Op::Load(offset) => offset,
            _ => 0,
        };
        self.place(self.g.args(v)[0], offset)
    }

    /// An address as part of an instruction. May work in `SPARE` and `OTHER`.
    pub(super) fn place(&mut self, base: Val, offset: i32) -> Place {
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
    pub(super) fn source(&mut self, v: Val) -> Source {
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
    pub(super) fn point(&mut self, v: Val, spare: Xmm) -> Xmm {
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

    pub(super) fn point_source(&mut self, v: Val, spare: Xmm) -> Point {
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
    pub(super) fn result(&self, v: Val) -> Reg {
        match self.places.of[v as usize] {
            Loc::Reg(r) => r,
            _ => WORK,
        }
    }

    pub(super) fn give(&mut self, v: Val, from: Reg) {
        self.mov(self.places.of[v as usize], Loc::Reg(from));
    }

    pub(super) fn point_result(&self, v: Val) -> Xmm {
        match self.places.of[v as usize] {
            Loc::Point(x) => x,
            _ => POINT,
        }
    }

    pub(super) fn give_point(&mut self, v: Val, from: Xmm) {
        self.mov(self.places.of[v as usize], Loc::Point(from));
    }
}
