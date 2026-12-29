//! Comparisons, the checks that can stop a program, and what those that fail hand over.

use super::{Answer, Cold, Emit, OTHER_POINT, POINT, SPARE, WORK};
use crate::asm::forms::{Place, Source};
use crate::asm::{Alu, Cc, Label, Reg};
use crate::codegen::{int_condition, DIVIDE_ERROR, INDEX_ERROR};
use crate::ir::Bin;
use crate::optimize::graph::{Op, Val, NONE};
use crate::optimize::registers::Loc;
use crate::optimize::select::takes_points;

impl Emit<'_> {
    /// How to find out whether a value is true.
    pub(super) fn answer(&mut self, v: Val) -> Answer {
        if let (true, Op::Bin(op)) = (self.shape.folded[v as usize], self.g.op(v)) {
            let [a, b, _] = self.g.args(v);
            return self.compare(op, a, b);
        }
        let r = self.word(v, WORK);
        self.a.test(r, r);
        Answer::When(Cc::Ne)
    }

    pub(super) fn compare(&mut self, op: Bin, a: Val, b: Val) -> Answer {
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
    pub(super) fn compare_points(&mut self, op: Bin, a: Val, b: Val) -> Answer {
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

    pub(super) fn in_range(&mut self, v: Val, i: Val, len: Val) {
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
    pub(super) fn cold_code(&mut self) {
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
}
