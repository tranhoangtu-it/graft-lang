//! What an operation is when something about its operands is known: another value, a constant,
//! or an operation that costs less. Whole numbers wrap, and numbers with a point are only
//! worked out here where nobody can tell the difference.

use super::graph::{Graph, Op, Val, NONE};
use crate::ir::{Bin, Un};

pub(super) enum Simple {
    /// Nothing better is known.
    Keep,
    Is(Val),
    Become(Op, [Val; 3]),
}

use Simple::{Become, Is, Keep};

/// `a op b` for whole numbers.
pub(super) fn whole(op: Bin, a: i64, b: i64) -> Option<i64> {
    let (x, y) = (a as u64, b as u64);
    let by = (b & 63) as u32;
    Some(match op {
        Bin::Add => a.wrapping_add(b),
        Bin::Sub => a.wrapping_sub(b),
        Bin::Mul => a.wrapping_mul(b),
        Bin::High => ((u128::from(x) * u128::from(y)) >> 64) as i64,
        Bin::And => a & b,
        Bin::Or => a | b,
        Bin::Xor => a ^ b,
        Bin::Shl => a.wrapping_shl(by),
        Bin::Shr => a.wrapping_shr(by),
        Bin::Ushr => x.wrapping_shr(by) as i64,
        Bin::Eq => i64::from(a == b),
        Bin::Ne => i64::from(a != b),
        Bin::Lt => i64::from(a < b),
        Bin::Le => i64::from(a <= b),
        Bin::Gt => i64::from(a > b),
        Bin::Ge => i64::from(a >= b),
        Bin::Ult => i64::from(x < y),
        Bin::Ule => i64::from(x <= y),
        Bin::Ugt => i64::from(x > y),
        Bin::Uge => i64::from(x >= y),
        _ => return None,
    })
}

/// The same for numbers with a point. Nothing for what is no number: which one of those the
/// processor gives is its own matter.
fn point(op: Bin, a: i64, b: i64) -> Option<i64> {
    let (x, y) = (f64::from_bits(a as u64), f64::from_bits(b as u64));
    let sum = match op {
        Bin::FAdd => x + y,
        Bin::FSub => x - y,
        Bin::FMul => x * y,
        Bin::FDiv => x / y,
        Bin::FEq => return Some(i64::from(x == y)),
        Bin::FNe => return Some(i64::from(x != y)),
        Bin::FLt => return Some(i64::from(x < y)),
        Bin::FLe => return Some(i64::from(x <= y)),
        Bin::FGt => return Some(i64::from(x > y)),
        Bin::FGe => return Some(i64::from(x >= y)),
        _ => return None,
    };
    (!sum.is_nan()).then(|| sum.to_bits() as i64)
}

fn single(op: Un, a: i64) -> Option<i64> {
    Some(match op {
        Un::Neg => a.wrapping_neg(),
        Un::BitNot => !a,
        Un::Not => i64::from(a == 0),
        Un::FNeg => a ^ i64::MIN,
        Un::ToFloat => (a as f64).to_bits() as i64,
        Un::ToInt | Un::Sqrt => return None,
    })
}

fn divided(remainder: bool, signed: bool, a: i64, b: i64) -> Option<i64> {
    let (x, y) = (a as u64, b as u64);
    match (signed, remainder) {
        _ if b == 0 => None,
        (true, false) => Some(a.wrapping_div(b)),
        (true, true) => Some(a.wrapping_rem(b)),
        (false, false) => Some((x / y) as i64),
        (false, true) => Some((x % y) as i64),
    }
}

/// `a op b` is `b other a`.
pub(super) fn swapped(op: Bin) -> Option<Bin> {
    Some(match op {
        Bin::Add | Bin::Mul | Bin::High | Bin::And | Bin::Or | Bin::Xor => op,
        Bin::Eq | Bin::Ne => op,
        Bin::Lt => Bin::Gt,
        Bin::Le => Bin::Ge,
        Bin::Gt => Bin::Lt,
        Bin::Ge => Bin::Le,
        Bin::Ult => Bin::Ugt,
        Bin::Ule => Bin::Uge,
        Bin::Ugt => Bin::Ult,
        Bin::Uge => Bin::Ule,
        Bin::FAdd | Bin::FMul | Bin::FEq | Bin::FNe => op,
        Bin::FLt => Bin::FGt,
        Bin::FLe => Bin::FGe,
        Bin::FGt => Bin::FLt,
        Bin::FGe => Bin::FLe,
        _ => return None,
    })
}

/// The comparison that is true exactly when `op` is not.
pub(super) fn opposite(op: Bin) -> Option<Bin> {
    Some(match op {
        Bin::Eq => Bin::Ne,
        Bin::Ne => Bin::Eq,
        Bin::Lt => Bin::Ge,
        Bin::Le => Bin::Gt,
        Bin::Gt => Bin::Le,
        Bin::Ge => Bin::Lt,
        Bin::Ult => Bin::Uge,
        Bin::Ule => Bin::Ugt,
        Bin::Ugt => Bin::Ule,
        Bin::Uge => Bin::Ult,
        // The others are false for what is no number.
        Bin::FEq => Bin::FNe,
        Bin::FNe => Bin::FEq,
        _ => return None,
    })
}

pub(super) fn is_comparison(op: Bin) -> bool {
    opposite(op).is_some() || matches!(op, Bin::FLt | Bin::FLe | Bin::FGt | Bin::FGe)
}

impl Graph {
    /// Whether the value is 0 or 1.
    pub(super) fn is_flag(&self, v: Val) -> bool {
        match self.op(v) {
            Op::Const(c) => c == 0 || c == 1,
            Op::Bin(op) => {
                let [a, b, _] = self.args(v);
                is_comparison(op)
                    || matches!(op, Bin::And | Bin::Or | Bin::Xor)
                        && self.is_flag(a)
                        && self.is_flag(b)
            }
            Op::Un(Un::Not) => true,
            _ => false,
        }
    }

    fn pair(&self, v: Val, wanted: Bin) -> Option<(Val, i64)> {
        match self.op(v) {
            Op::Bin(op) if op == wanted => {
                let [a, b, _] = self.args(v);
                Some((a, self.constant(b)?))
            }
            _ => None,
        }
    }

    /// What `op` of these operands is.
    pub(super) fn simple(&mut self, op: Op, args: [Val; 3]) -> Simple {
        match op {
            Op::Bin(op) => self.simple_bin(op, args[0], args[1]),
            Op::Un(op) => self.simple_un(op, args[0]),
            Op::Div {
                remainder, signed, ..
            } => {
                let Some(b) = self.constant(args[1]) else {
                    return Keep;
                };
                if let Some(a) = self.constant(args[0]) {
                    return match divided(remainder, signed, a, b) {
                        Some(v) => Is(self.number(v)),
                        None => Keep,
                    };
                }
                match (b, remainder) {
                    (1, false) => Is(args[0]),
                    (1, true) => Is(self.number(0)),
                    (-1, true) if signed => Is(self.number(0)),
                    (-1, false) if signed => Become(Op::Un(Un::Neg), [args[0], NONE, NONE]),
                    _ => Keep,
                }
            }
            Op::Scaled(scale) => match self.constant(args[1]) {
                Some(c) => {
                    let by = self.number(c.wrapping_mul(i64::from(scale)));
                    Become(Op::Bin(Bin::Add), [args[0], by, NONE])
                }
                None => Keep,
            },
            Op::Select => match self.constant(args[0]) {
                Some(0) => Is(args[2]),
                Some(_) => Is(args[1]),
                None if args[1] == args[2] => Is(args[1]),
                None => Keep,
            },
            _ => Keep,
        }
    }

    fn simple_un(&mut self, op: Un, a: Val) -> Simple {
        if let Some(c) = self.constant(a) {
            return match single(op, c) {
                Some(v) => Is(self.number(v)),
                None => Keep,
            };
        }
        match (op, self.op(a)) {
            (Un::Not, Op::Bin(inner)) => match opposite(inner) {
                Some(other) => Become(Op::Bin(other), self.args(a)),
                None => Keep,
            },
            (Un::Not | Un::Neg | Un::BitNot | Un::FNeg, Op::Un(inner)) if inner == op => {
                Is(self.args(a)[0])
            }
            _ => Keep,
        }
    }

    fn simple_bin(&mut self, op: Bin, a: Val, b: Val) -> Simple {
        let (x, y) = (self.constant(a), self.constant(b));
        if let (Some(x), Some(y)) = (x, y) {
            if let Some(v) = whole(op, x, y).or_else(|| point(op, x, y)) {
                return Is(self.number(v));
            }
            return Keep;
        }
        if x.is_some() {
            // Constants stand on the right.
            if let Some(other) = swapped(op) {
                return Become(Op::Bin(other), [b, a, NONE]);
            }
            if let (Some(0), Bin::Shl | Bin::Shr | Bin::Ushr) = (x, op) {
                return Is(a);
            }
        }
        if a == b {
            match op {
                Bin::Sub | Bin::Xor | Bin::Ne | Bin::Lt | Bin::Gt | Bin::Ult | Bin::Ugt => {
                    return Is(self.number(0));
                }
                Bin::Eq | Bin::Le | Bin::Ge | Bin::Ule | Bin::Uge => return Is(self.number(1)),
                Bin::And | Bin::Or => return Is(a),
                _ => {}
            }
        }
        let Some(c) = y else {
            return Keep;
        };
        if let (Bin::Add, Op::Frame(frame, first)) = (op, self.op(a)) {
            if let Some(at) = i32::try_from(c).ok().and_then(|c| first.checked_add(c)) {
                return Is(self.free(Op::Frame(frame, at)));
            }
        }
        let with = |g: &mut Graph, op: Bin, of: Val, c: i64| {
            let c = g.number(c);
            Become(Op::Bin(op), [of, c, NONE])
        };
        match (op, c) {
            (Bin::Add | Bin::Sub | Bin::Or | Bin::Xor | Bin::Shl | Bin::Shr | Bin::Ushr, 0) => {
                return Is(a);
            }
            (Bin::Mul | Bin::High | Bin::And, 0) => return Is(b),
            (Bin::High, 1) => return Is(self.number(0)),
            (Bin::Mul, 1) | (Bin::And, -1) => return Is(a),
            (Bin::Mul, -1) => return Become(Op::Un(Un::Neg), [a, NONE, NONE]),
            (Bin::And, 1) if self.is_flag(a) => return Is(a),
            (Bin::Eq | Bin::Ne, 0) if matches!(self.op(a), Op::Symbol(_) | Op::Frame(..)) => {
                // Nothing lies at the address 0.
                return Is(self.number(i64::from(op == Bin::Ne)));
            }
            (Bin::Ult, 0) => return Is(self.number(0)),
            (Bin::Uge, 0) => return Is(self.number(1)),
            (Bin::Ne, 0) | (Bin::Eq, 1) if self.is_flag(a) => return Is(a),
            (Bin::Eq, 0) | (Bin::Ne, 1) if self.is_flag(a) => {
                return Become(Op::Un(Un::Not), [a, NONE, NONE]);
            }
            _ => {}
        }
        match op {
            Bin::Sub => return with(self, Bin::Add, a, c.wrapping_neg()),
            Bin::Mul if c > 0 && c.count_ones() == 1 => {
                return with(self, Bin::Shl, a, i64::from(c.trailing_zeros()));
            }
            Bin::Add | Bin::Mul | Bin::And | Bin::Or | Bin::Xor => {
                if let Some((of, first)) = self.pair(a, op) {
                    if let Some(both) = whole(op, first, c) {
                        return with(self, op, of, both);
                    }
                }
            }
            Bin::Eq | Bin::Ne => {
                if let Some((of, first)) = self.pair(a, Bin::Add) {
                    return with(self, op, of, c.wrapping_sub(first));
                }
            }
            _ => {}
        }
        Keep
    }
}
