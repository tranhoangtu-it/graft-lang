//! Division and remainder: by a constant without a division instruction, by anything
//! else with the cases the processor refuses taken out first.

use super::{ColdPath, Fault, Gen, Res};
use crate::asm::{Alu, Cc, Label, Opd, Reg};
use crate::ir::Expr;

/// Multiplier and shift that turn signed division by `d` into a high multiply
/// (Hacker's Delight, "magic number for signed division"). Valid for |d| >= 2.
pub(crate) fn magic(d: i64) -> (i64, u32) {
    const TWO63: u64 = 1 << 63;
    let ad = d.unsigned_abs();
    let t = TWO63 + ((d as u64) >> 63);
    let anc = t - 1 - t % ad;
    let mut p = 63u32;
    let (mut q1, mut r1) = (TWO63 / anc, TWO63 % anc);
    let (mut q2, mut r2) = (TWO63 / ad, TWO63 % ad);
    loop {
        p += 1;
        q1 = q1.wrapping_mul(2);
        r1 = r1.wrapping_mul(2);
        if r1 >= anc {
            q1 = q1.wrapping_add(1);
            r1 -= anc;
        }
        q2 = q2.wrapping_mul(2);
        r2 = r2.wrapping_mul(2);
        if r2 >= ad {
            q2 = q2.wrapping_add(1);
            r2 -= ad;
        }
        let delta = ad - r2;
        if !(q1 < delta || (q1 == delta && r1 == 0)) {
            break;
        }
    }
    let m = q2.wrapping_add(1) as i64;
    (if d < 0 { m.wrapping_neg() } else { m }, p - 64)
}

impl Gen<'_> {
    /// Division by zero is a runtime error; `i64::MIN / -1` wraps to `i64::MIN`
    /// and `i64::MIN % -1` is 0.
    pub(super) fn divide(&mut self, l: &Expr, r: &Expr, remainder: bool, line: u32) -> Res {
        match r {
            Expr::Const(0) => {
                self.expr(l)?;
                let at = self.divide_fault(line);
                self.a.jmp(at);
            }
            Expr::Const(1) => {
                self.expr(l)?;
                if remainder {
                    self.a.xor_eax_eax();
                }
            }
            Expr::Const(-1) => {
                self.expr(l)?;
                if remainder {
                    self.a.xor_eax_eax();
                } else {
                    self.a.neg_rax();
                }
            }
            Expr::Const(c) if *c != i64::MIN => {
                self.expr(l)?;
                self.divide_by_constant(*c, remainder);
            }
            _ => {
                let o = self.eval_pair(l, r)?;
                self.a.mov_opd(Reg::Rcx, o);
                self.checked_divide(remainder, line);
            }
        }
        Ok(())
    }

    /// The same for numbers without a sign.
    pub(super) fn divide_unsigned(
        &mut self,
        l: &Expr,
        r: &Expr,
        remainder: bool,
        line: u32,
    ) -> Res {
        let small = match r {
            Expr::Const(c @ (0 | 1)) => return self.divide(l, &Expr::Const(*c), remainder, line),
            Expr::Const(c) if *c > 0 => Some(*c),
            _ => None,
        };
        let done = self.a.new_label();
        if let Some(c) = small {
            self.expr(l)?;
            // Below 2^63 both ways are the same, and the signed one needs no division.
            let large = self.a.new_label();
            self.a.test_rax_rax();
            self.a.jcc(Cc::L, large);
            self.divide_by_constant(c, remainder);
            self.a.jmp(done);
            self.a.bind(large);
            self.a.mov_imm(Reg::Rcx, c);
        } else {
            let o = self.eval_pair(l, r)?;
            self.a.mov_opd(Reg::Rcx, o);
            let zero = self.divide_fault(line);
            self.a.test_rcx_rcx();
            self.a.jcc(Cc::E, zero);
        }
        self.a.div_rcx();
        if remainder {
            self.a.mov_rax_rdx();
        }
        self.a.bind(done);
        Ok(())
    }

    fn divide_fault(&mut self, line: u32) -> Label {
        let at = self.a.new_label();
        self.cold.push(ColdPath {
            at,
            line,
            fault: Fault::DivideByZero,
        });
        at
    }

    /// rax = rax / c (or % c) for a constant `c` with |c| >= 2: a high multiply by
    /// a precomputed reciprocal instead of the slow `idiv`.
    fn divide_by_constant(&mut self, c: i64, remainder: bool) {
        let (m, shift) = magic(c);
        self.a.mov_rr(Reg::Rcx, Reg::Rax); // n, kept for the correction and the remainder
        self.a.mov_imm(Reg::Rax, m);
        self.a.imul_wide(Reg::Rcx); // rdx = high 64 bits of m * n
        if c > 0 && m < 0 {
            self.a.alu_opd(Alu::Add, Reg::Rdx, Opd::Reg(Reg::Rcx));
        } else if c < 0 && m > 0 {
            self.a.alu_opd(Alu::Sub, Reg::Rdx, Opd::Reg(Reg::Rcx));
        }
        if shift > 0 {
            self.a.sar_imm(Reg::Rdx, shift as u8);
        }
        self.a.mov_rr(Reg::Rax, Reg::Rdx);
        self.a.shr_imm(Reg::Rax, 63); // +1 for negative quotients: round toward zero
        self.a.alu_opd(Alu::Add, Reg::Rax, Opd::Reg(Reg::Rdx)); // rax = quotient
        if remainder {
            match i32::try_from(c) {
                Ok(small) => self.a.imul_opd(Reg::Rax, Opd::Imm(small)),
                Err(_) => {
                    self.a.mov_imm(Reg::Rdx, c);
                    self.a.imul_opd(Reg::Rax, Opd::Reg(Reg::Rdx));
                }
            }
            self.a.alu_opd(Alu::Sub, Reg::Rcx, Opd::Reg(Reg::Rax));
            self.a.mov_rr(Reg::Rax, Reg::Rcx); // n - quotient * c
        }
    }

    /// rax = lhs, rcx = rhs, with the zero and -1 cases handled at run time.
    fn checked_divide(&mut self, remainder: bool, line: u32) {
        let normal = self.a.new_label();
        let done = self.a.new_label();
        let zero = self.divide_fault(line);
        self.a.test_rcx_rcx();
        self.a.jcc(Cc::E, zero);
        self.a.cmp_rcx_m1();
        self.a.jcc(Cc::Ne, normal);
        if remainder {
            self.a.xor_eax_eax();
        } else {
            self.a.neg_rax();
        }
        self.a.jmp(done);
        self.a.bind(normal);
        self.a.cqo();
        self.a.idiv_rcx();
        if remainder {
            self.a.mov_rax_rdx();
        }
        self.a.bind(done);
    }
}

#[cfg(test)]
mod tests {
    use super::magic;

    /// The exact arithmetic `divide_by_constant` emits, step by step.
    fn quotient(n: i64, d: i64) -> i64 {
        let (m, shift) = magic(d);
        let mut q = ((i128::from(m) * i128::from(n)) >> 64) as i64;
        if d > 0 && m < 0 {
            q = q.wrapping_add(n);
        } else if d < 0 && m > 0 {
            q = q.wrapping_sub(n);
        }
        q >>= shift;
        q.wrapping_add(((q as u64) >> 63) as i64)
    }

    fn remainder(n: i64, d: i64) -> i64 {
        n.wrapping_sub(quotient(n, d).wrapping_mul(d))
    }

    #[test]
    fn multiply_by_reciprocal_equals_hardware_division() {
        let mut divisors: Vec<i64> = (-300..=300).filter(|d: &i64| d.abs() >= 2).collect();
        divisors.extend([
            i64::MAX,
            i64::MIN + 1,
            1 << 31,
            -(1 << 31),
            1 << 32,
            1 << 62,
            -(1 << 62),
            1_000_000_007,
            -1_000_000_007,
            641,
            6_700_417,
            0x7FFF_FFFF,
            0x8000_0001,
        ]);
        let mut dividends: Vec<i64> = vec![
            i64::MIN,
            i64::MIN + 1,
            i64::MAX,
            i64::MAX - 1,
            0,
            1,
            -1,
            1 << 31,
            -(1 << 31),
            1 << 32,
            1 << 62,
            -(1 << 62),
        ];
        dividends.extend(-3000..=3000);
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..3000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            dividends.push(x as i64);
        }
        for &d in &divisors {
            let mut around_multiples = Vec::new();
            for k in [-3i64, -2, -1, 1, 2, 3, 1000, -1000] {
                for delta in [-1i64, 0, 1] {
                    around_multiples.push(k.wrapping_mul(d).wrapping_add(delta));
                }
            }
            for &n in dividends.iter().chain(&around_multiples) {
                assert_eq!(quotient(n, d), n.wrapping_div(d), "{n} / {d}");
                assert_eq!(remainder(n, d), n.wrapping_rem(d), "{n} % {d}");
            }
        }
    }
}
