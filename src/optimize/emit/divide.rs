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
                self.divide_by_constant(n, c, remainder)
            }
            (Some(c), false) if c > 0 && c.count_ones() == 1 => {
                self.word_to(WORK, a);
                match i32::try_from(c - 1) {
                    _ if !remainder => {
                        let by = c.trailing_zeros() as u8;
                        self.a.shift(Shift::Right, WORK, by);
                    }
                    Ok(mask) => self.a.alu(Alu::And, WORK, Source::Imm(mask)),
                    Err(_) => {
                        self.a.mov_imm(SPARE, c - 1);
                        self.a.alu(Alu::And, WORK, Source::Reg(SPARE));
                    }
                }
                WORK
            }
            (Some(c), false) if c > 1 => {
                // Below 2^63 both ways are the same, and the signed one needs no division.
                let [large, done] = [self.a.new_label(), self.a.new_label()];
                let n = self.word(a, SPARE);
                self.a.test(n, n);
                self.a.jcc(Cc::L, large);
                let from = self.divide_by_constant(n, c, remainder);
                self.a.mov_opd(WORK, crate::asm::Opd::Reg(from));
                self.a.jmp(done);
                self.a.bind(large);
                self.a.mov_opd(WORK, crate::asm::Opd::Reg(n));
                self.a.mov_imm(SPARE, c);
                self.a.div_rcx();
                if remainder {
                    self.a.mov_rax_rdx();
                }
                self.a.bind(done);
                WORK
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

    /// `n / c` or `n % c` for a constant of at least 2 or at most -2: a high multiply by
    /// what comes close to `1 / c`. `n` stays as it is.
    fn divide_by_constant(&mut self, n: Reg, c: i64, remainder: bool) -> Reg {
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
        if !remainder {
            return WORK;
        }
        match i32::try_from(c) {
            Ok(small) => self.a.mul_by(WORK, WORK, small),
            Err(_) => {
                self.a.mov_imm(OTHER, c);
                self.a.mul(WORK, Source::Reg(OTHER));
            }
        }
        if n != SPARE {
            self.a.mov_rr(SPARE, n);
        }
        self.a.alu(Alu::Sub, SPARE, Source::Reg(WORK));
        SPARE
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
