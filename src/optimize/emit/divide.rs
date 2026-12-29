//! Division in a release build: by a constant without a division instruction, by anything else
//! with the case the processor refuses taken out first. That the divisor is not 0 was checked
//! before.

use super::{Emit, OTHER, SPARE, WORK};
use crate::asm::forms::Source;
use crate::asm::{Alu, Cc, Reg, Shift};
use crate::codegen::magic;
use crate::optimize::graph::Val;

impl Emit<'_> {
    pub(super) fn divide(&mut self, v: Val, a: Val, b: Val, remainder: bool, signed: bool) {
        let from = match (self.g.constant(b), signed) {
            (Some(c), true) if c > 1 && c.count_ones() == 1 => {
                self.divide_by_power(a, c, remainder)
            }
            (Some(c), true) if c != i64::MIN && c.unsigned_abs() > 1 => {
                let n = self.word(a, SPARE);
                let q = self.divide_by_constant(n, c);
                if remainder {
                    return self.rest(v, n, q, c);
                }
                q
            }
            (Some(c), false) if c > 0 && c.count_ones() == 1 => {
                return self.cut(v, a, c, remainder);
            }
            (Some(c), false) if c > 1 => {
                // Below 2^63 both ways are the same, and the signed one needs no division.
                let [large, done] = [self.a.new_label(), self.a.new_label()];
                let n = self.word(a, SPARE);
                self.a.test(n, n);
                self.a.jcc(Cc::L, large);
                let q = self.divide_by_constant(n, c);
                match remainder {
                    true => self.rest(v, n, q, c),
                    false => self.give(v, q),
                }
                self.a.jmp(done);
                self.a.bind(large);
                // The first way did not touch what is needed here.
                self.word_to(WORK, a);
                self.a.mov_imm(SPARE, c);
                self.a.div_rcx();
                self.give(v, if remainder { OTHER } else { WORK });
                self.a.bind(done);
                return;
            }
            _ => {
                self.word_to(SPARE, b);
                self.word_to(WORK, a);
                match signed {
                    true => self.divide_by_any(remainder),
                    false => {
                        self.a.div_rcx();
                        if remainder {
                            OTHER
                        } else {
                            WORK
                        }
                    }
                }
            }
        };
        self.give(v, from);
    }

    /// The same when neither of the two is negative.
    pub(super) fn divide_small(&mut self, v: Val, a: Val, b: Val, remainder: bool) {
        let from = match self.g.constant(b) {
            Some(c) if c.count_ones() == 1 => return self.cut(v, a, c, remainder),
            Some(c) => {
                let n = self.word(a, SPARE);
                let (m, shift) = magic(c);
                self.a.mov_imm(WORK, m);
                self.a.imul_wide(n);
                if m < 0 {
                    self.a.alu(Alu::Add, OTHER, Source::Reg(n));
                }
                if shift > 0 {
                    self.a.shift(Shift::RightSigned, OTHER, shift as u8);
                }
                match remainder {
                    true => return self.rest(v, n, OTHER, c),
                    false => OTHER,
                }
            }
            None => {
                self.word_to(SPARE, b);
                self.word_to(WORK, a);
                self.a.div_rcx();
                match remainder {
                    true => OTHER,
                    false => WORK,
                }
            }
        };
        self.give(v, from);
    }

    /// By 2, 4, 8 and so on, for a number without a sign.
    fn cut(&mut self, v: Val, a: Val, c: i64, remainder: bool) {
        let d = self.result(v);
        self.word_to(d, a);
        match i32::try_from(c - 1) {
            _ if !remainder => self.a.shift(Shift::Right, d, c.trailing_zeros() as u8),
            Ok(mask) => self.a.alu(Alu::And, d, Source::Imm(mask)),
            Err(_) => {
                self.a.mov_imm(SPARE, c - 1);
                self.a.alu(Alu::And, d, Source::Reg(SPARE));
            }
        }
        self.give(v, d);
    }

    /// Leaves `n - q * c` as the value `v`. `q` is `WORK` or `OTHER`.
    fn rest(&mut self, v: Val, n: Reg, q: Reg, c: i64) {
        let d = match self.result(v) {
            WORK => SPARE,
            d => d,
        };
        match i32::try_from(c) {
            Ok(small) => self.a.mul_by(WORK, q, small),
            Err(_) => {
                self.a.mov_rr(WORK, q);
                self.a.mov_imm(OTHER, c);
                self.a.mul(WORK, Source::Reg(OTHER));
            }
        }
        if n != d {
            self.a.mov_rr(d, n);
        }
        self.a.alu(Alu::Sub, d, Source::Reg(WORK));
        self.give(v, d);
    }

    /// By 2, 4, 8 and so on. Rounding goes towards zero, so a negative number gets what it
    /// lacks to the next multiple first.
    fn divide_by_power(&mut self, a: Val, c: i64, remainder: bool) -> Reg {
        let by = c.trailing_zeros() as u8;
        let n = self.word(a, SPARE);
        self.a.mov_rr(WORK, n);
        if by > 1 {
            self.a.shift(Shift::RightSigned, WORK, 63);
        }
        self.a.shift(Shift::Right, WORK, 64 - by);
        if !remainder {
            self.a.alu(Alu::Add, WORK, Source::Reg(n));
            self.a.shift(Shift::RightSigned, WORK, by);
            return WORK;
        }
        self.a.mov_rr(OTHER, WORK);
        self.a.alu(Alu::Add, WORK, Source::Reg(n));
        match i32::try_from(c - 1) {
            Ok(mask) => self.a.alu(Alu::And, WORK, Source::Imm(mask)),
            Err(_) => {
                self.a.shift(Shift::Left, WORK, 64 - by);
                self.a.shift(Shift::Right, WORK, 64 - by);
            }
        }
        self.a.alu(Alu::Sub, WORK, Source::Reg(OTHER));
        WORK
    }

    /// `n / c` for a constant of at least 2 or at most -2: a high multiply by what comes close
    /// to `1 / c`. `n` stays as it is.
    fn divide_by_constant(&mut self, n: Reg, c: i64) -> Reg {
        let (m, shift) = magic(c);
        self.a.mov_imm(WORK, m);
        self.a.imul_wide(n);
        if c > 0 && m < 0 {
            self.a.alu(Alu::Add, OTHER, Source::Reg(n));
        } else if c < 0 && m > 0 {
            self.a.alu(Alu::Sub, OTHER, Source::Reg(n));
        }
        // One more for a negative quotient, which rounds towards zero.
        self.a.mov_rr(WORK, OTHER);
        self.a.shift(Shift::Right, WORK, 63);
        if shift > 0 {
            self.a.shift(Shift::RightSigned, OTHER, shift as u8);
        }
        self.a.alu(Alu::Add, WORK, Source::Reg(OTHER));
        WORK
    }

    /// `rax` by `rcx`. The smallest number by -1 has no answer for the processor.
    fn divide_by_any(&mut self, remainder: bool) -> Reg {
        let [usual, done] = [self.a.new_label(), self.a.new_label()];
        self.a.cmp_rcx_m1();
        self.a.jcc(Cc::Ne, usual);
        match remainder {
            true => self.a.clear(OTHER),
            false => self.a.neg(WORK),
        }
        self.a.jmp(done);
        self.a.bind(usual);
        self.a.divide_signed(SPARE);
        self.a.bind(done);
        if remainder {
            OTHER
        } else {
            WORK
        }
    }
}
