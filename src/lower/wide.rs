//! Numbers of 128 bits: two words, the upper one first. What takes a few steps is written out
//! here, and everything else is a function of `u128.gft` or `i128.gft`.

use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::{wide_value, Kind, Node};
use crate::check;
use crate::ir::{Bin, Callee, Expr, Stmt, Un};
use crate::types::{Ty, Whole, BIG, I128, U128, U64};

/// The upper and the lower word.
type Pair = [Expr; 2];

/// The bits of an `f64` and of an `f32`, for the nearest one to a whole number. One more says
/// whether there was anything below them, and one is for the half.
const BITS_OF_F64: i64 = 55;
const BITS_OF_F32: i64 = 26;

fn pair(words: Vec<Expr>) -> R<Pair> {
    let given = words.len();
    words
        .try_into()
        .or_else(|_| internal(format!("a number of 128 bits in {given} words")))
}

fn is_zero(e: &Expr) -> bool {
    matches!(e, Expr::Const(0))
}

/// `a + b`, where one of the two is often known to be 0.
fn plus(a: Expr, b: Expr) -> Expr {
    match is_zero(&a) {
        true => b,
        false => Expr::bin(Bin::Add, a, b),
    }
}

/// `a op b` for what has no effect beside a 0.
fn with(op: Bin, a: Expr, b: Expr) -> Expr {
    match (op, is_zero(&a), is_zero(&b)) {
        (Bin::And | Bin::Mul, true, _) | (Bin::And | Bin::Mul, _, true) => Expr::Const(0),
        (Bin::Or | Bin::Xor, true, _) => b,
        (Bin::Or | Bin::Xor, _, true) => a,
        _ => Expr::bin(op, a, b),
    }
}

impl<'a> Lowerer<'a> {
    /// The words of a literal.
    pub(super) fn wide_literal(n: &Node) -> Vec<Expr> {
        Self::wide_words(wide_value(&n.val).unwrap_or(0))
    }

    fn wide_words(v: u128) -> Vec<Expr> {
        [(v >> 64) as i64, v as i64].map(Expr::Const).to_vec()
    }

    /// Whether an operator has a number of 128 bits on one of its sides.
    pub(super) fn is_wide_operator(&self, n: &Node) -> R<bool> {
        for side in &n.kids {
            if self.seen(side)?.is_wide() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `a op b`, `-a` or `!a` for such numbers.
    pub(super) fn wide_operator(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let ty = self.seen(&n.kids[0])?;
        let mut words = self.value_of(&n.kids[0], ty)?;
        let Some(right) = n.kids.get(1) else {
            self.hold_all(&mut words);
            return Ok(self.wide_unary(&n.val, pair(words)?));
        };
        let other = self.seen(right)?;
        let more = self.after(&mut words, |s| s.value_of(right, other))?;
        self.wide_operation(&n.val, (ty, words), (other, more), n)
    }

    fn wide_unary(&mut self, op: &str, [high, low]: Pair) -> Vec<Expr> {
        let not = |e: Expr| Expr::Un(Un::BitNot, Box::new(e));
        if op == "!" {
            return vec![not(high), not(low)];
        }
        // `!a + 1`: the upper word gets the 1 only if the lower one starts over.
        let borrow = Expr::bin(Bin::Ne, low.clone(), Expr::Const(0));
        let neg = |e: Expr| Expr::Un(Un::Neg, Box::new(e));
        vec![Expr::bin(Bin::Sub, neg(high), borrow), neg(low)]
    }

    /// `a op b`, with the words of each and its type. `n` is the node to blame.
    pub(super) fn wide_operation(
        &mut self,
        op: &str,
        (ty, mut a): (Ty, Vec<Expr>),
        (other, mut b): (Ty, Vec<Expr>),
        n: &Node,
    ) -> R<Vec<Expr>> {
        if matches!(op, "<<" | ">>") {
            // By how many bits is said by the lower word.
            let by = b.pop().unwrap_or(Expr::Const(0));
            self.discard(b);
            if !ty.is_wide() {
                let word = a.pop().unwrap_or(Expr::Const(0));
                return Ok(vec![self.operation(op, ty, word, by, 0)?]);
            }
            return self.wide_shift(op, ty, a, by);
        }
        if ty != other {
            return internal(format!("`{op}` of `{}` and `{}`", ty.name(), other.name()));
        }
        let bits = match op {
            "&" => Some(Bin::And),
            "|" => Some(Bin::Or),
            "^" => Some(Bin::Xor),
            _ => None,
        };
        if let Some(bin) = bits {
            let both = a.into_iter().zip(b);
            return Ok(both.map(|(a, b)| with(bin, a, b)).collect());
        }
        if matches!(op, "/" | "%") {
            let function = match (op, ty) {
                ("/", U128) => "__wide_div",
                ("%", U128) => "__wide_rem",
                ("/", _) => "__wide_idiv",
                _ => "__wide_irem",
            };
            a.extend(b);
            a.extend(self.blame(n));
            let symbol = self.symbol_of(function, &[]);
            return self.result_of(Callee::Fn(symbol), a, ty);
        }
        self.hold_all(&mut a);
        self.hold_all(&mut b);
        let (a, b) = (pair(a)?, pair(b)?);
        match op {
            "+" | "-" => Ok(self.wide_sum(op == "+", a, b)),
            "*" => {
                let [ah, al] = a;
                let [bh, bl] = b;
                let across = plus(
                    with(Bin::Mul, ah, bl.clone()),
                    with(Bin::Mul, al.clone(), bh),
                );
                let high = Expr::bin(Bin::High, al.clone(), bl.clone());
                Ok(vec![plus(high, across), Expr::bin(Bin::Mul, al, bl)])
            }
            "==" => Ok(vec![Self::wide_equal(a, b)]),
            "!=" => Ok(vec![Self::wide_equal(a, b).negated()]),
            "<" => Ok(vec![Self::wide_less(ty, a, b)]),
            ">" => Ok(vec![Self::wide_less(ty, b, a)]),
            "<=" => Ok(vec![Self::wide_less(ty, b, a).negated()]),
            ">=" => Ok(vec![Self::wide_less(ty, a, b).negated()]),
            _ => internal(format!("no operator `{op}` for `{}`", ty.name())),
        }
    }

    /// `a + b`, or `a - b` if nothing `is_added`.
    fn wide_sum(&mut self, is_added: bool, [ah, al]: Pair, [bh, bl]: Pair) -> Vec<Expr> {
        let bin = if is_added { Bin::Add } else { Bin::Sub };
        let mut low = Expr::bin(bin, al.clone(), bl.clone());
        self.hold(&mut low);
        // It starts over exactly when the sum is less than what was added to, or the number less
        // than what is taken away.
        let carry = match is_added {
            true => Expr::bin(Bin::Ult, low.clone(), al),
            false => Expr::bin(Bin::Ult, al, bl),
        };
        let mut high = Expr::bin(bin, Expr::bin(bin, ah, bh), carry);
        self.hold(&mut high);
        vec![high, low]
    }

    /// 1 if the two are the same, else 0. All words can be read more than once.
    fn wide_equal([ah, al]: Pair, [bh, bl]: Pair) -> Expr {
        let differs = with(Bin::Or, with(Bin::Xor, ah, bh), with(Bin::Xor, al, bl));
        Expr::bin(Bin::Eq, differs, Expr::Const(0))
    }

    /// 1 if `a` is less than `b`, else 0.
    fn wide_less(ty: Ty, [ah, al]: Pair, [bh, bl]: Pair) -> Expr {
        let less = if ty == I128 { Bin::Lt } else { Bin::Ult };
        let same = Expr::bin(Bin::Eq, ah.clone(), bh.clone());
        let below = Expr::bin(Bin::Ult, al, bl);
        let above = Expr::bin(less, ah, bh);
        Expr::bin(Bin::Or, above, Expr::bin(Bin::And, same, below))
    }

    fn wide_shift(&mut self, op: &str, ty: Ty, mut a: Vec<Expr>, by: Expr) -> R<Vec<Expr>> {
        let Expr::Const(by) = by else {
            let function = match (op, ty) {
                ("<<", _) => "__wide_shl",
                (_, U128) => "__wide_shr",
                _ => "__wide_sar",
            };
            a.push(by);
            let symbol = self.symbol_of(function, &[]);
            return self.result_of(Callee::Fn(symbol), a, ty);
        };
        self.hold_all(&mut a);
        let [high, low] = pair(a)?;
        let shift = |bin: Bin, e: Expr, by: i64| match is_zero(&e) {
            true => e,
            false => Expr::bin(bin, e, Expr::Const(by)),
        };
        let right = if ty == I128 { Bin::Shr } else { Bin::Ushr };
        let over = by & 63;
        Ok(match (op, by & 127) {
            (_, 0) => vec![high, low],
            ("<<", 64) => vec![low, Expr::Const(0)],
            ("<<", 65..) => vec![shift(Bin::Shl, low, over), Expr::Const(0)],
            ("<<", _) => {
                let crosses = shift(Bin::Ushr, low.clone(), 64 - over);
                let stays = shift(Bin::Shl, high, over);
                vec![with(Bin::Or, stays, crosses), shift(Bin::Shl, low, over)]
            }
            (_, 64..) => {
                let fill = match ty {
                    I128 => shift(right, high.clone(), 63),
                    _ => Expr::Const(0),
                };
                let low = match over {
                    0 => high,
                    _ => shift(right, high, over),
                };
                vec![fill, low]
            }
            _ => {
                let crosses = shift(Bin::Shl, high.clone(), 64 - over);
                let stays = shift(Bin::Ushr, low, over);
                vec![shift(right, high, over), with(Bin::Or, stays, crosses)]
            }
        })
    }

    // ---- for values of any type ---------------------------------------------

    /// The words of two numbers that are only looked at, where they are.
    fn wide_seen(&mut self, a: Expr, b: Expr) -> R<(Pair, Pair)> {
        let mut words = [a, b];
        self.hold_all(&mut words);
        let [mut a, mut b] = words.map(|at| Place::at(at).words(2));
        self.hold_all(&mut a);
        self.hold_all(&mut b);
        Ok((pair(a)?, pair(b)?))
    }

    /// The same as `equal` for two of them, by the words that stand for them.
    pub(super) fn wide_same(&mut self, a: Expr, b: Expr) -> R<Expr> {
        let (a, b) = self.wide_seen(a, b)?;
        Ok(Self::wide_equal(a, b))
    }

    /// The same as `order`.
    pub(super) fn wide_order(&mut self, ty: Ty, a: Expr, b: Expr) -> R<Expr> {
        let (a, b) = self.wide_seen(a, b)?;
        let above = Self::wide_less(ty, b.clone(), a.clone());
        Ok(Expr::bin(Bin::Sub, above, Self::wide_less(ty, a, b)))
    }

    /// Whether the number at `place` is the one, or one of those, that a pattern names.
    pub(super) fn fits_wide(&mut self, p: &Node, ty: Ty, place: &Place) -> R<Expr> {
        let place = self.steady_place(place.clone());
        let mut words = place.words(2);
        self.hold_all(&mut words);
        let own = pair(words)?;
        let end = |n: &Node| match check::number(n, ty) {
            Some(v) => pair(Self::wide_words(v.1)),
            None => internal("a pattern of no kind"),
        };
        if p.kind != Kind::RangePattern {
            return Ok(Self::wide_equal(own, end(p)?));
        }
        let above = Self::wide_less(ty, own.clone(), end(&p.kids[0])?).negated();
        let below = Self::wide_less(ty, end(&p.kids[1])?, own).negated();
        Ok(Expr::All(Box::new(above), Box::new(below)))
    }

    // ---- conversions ----------------------------------------------------------

    /// A whole number of one word as one of two.
    fn widened(&mut self, from: Ty, word: Expr) -> Vec<Expr> {
        let is_signed = match from {
            Ty::I64 => true,
            Ty::Int(kind) => kind.is_signed(),
            _ => false,
        };
        let word = self.steady(word);
        let high = match (&word, is_signed) {
            (Expr::Const(v), true) => Expr::Const(v >> 63),
            (_, true) => Expr::bin(Bin::Shr, word.clone(), Expr::Const(63)),
            _ => Expr::Const(0),
        };
        vec![high, word]
    }

    /// What `as` makes of the number `words` of type `from`, if one of the types has 128 bits.
    /// `to` is a number, and so is `from`, a text or a `big`.
    pub(super) fn wide_conversion(
        &mut self,
        n: &'a Node,
        from: Ty,
        to: Ty,
    ) -> R<Option<Vec<Expr>>> {
        let arg = &n.kids[0];
        if from.is_wide() {
            let words = self.value_of(arg, from)?;
            let point = match from {
                U128 => "__wide_to_point",
                _ => "__signed_to_point",
            };
            return Ok(Some(match to {
                U128 | I128 => words,
                Ty::F64 | Ty::F32 => {
                    let mut words = words;
                    words.push(Expr::Const(match to {
                        Ty::F64 => BITS_OF_F64,
                        _ => BITS_OF_F32,
                    }));
                    let number = self.runtime(point, words);
                    vec![match to {
                        Ty::F32 => self.rounded(number),
                        _ => number,
                    }]
                }
                _ => {
                    let [high, low] = pair(words)?;
                    self.discard(vec![high]);
                    vec![super::types::fit(to, low)]
                }
            }));
        }
        if !to.is_wide() {
            return Ok(None);
        }
        let function = match (from, to) {
            (Ty::String, U128) => "__u128_in",
            (Ty::String, _) => "__i128_in",
            (BIG, U128) => "__big_to_u128",
            (BIG, _) => "__big_to_i128",
            (Ty::F64 | Ty::F32, U128) => "__point_to_u128",
            (Ty::F64 | Ty::F32, _) => "__point_to_i128",
            _ => return Ok(None),
        };
        let mut words = vec![self.lend(arg, from)?];
        if matches!(from, Ty::String | BIG) {
            words.extend(self.blame(n));
        }
        let symbol = self.symbol_of(function, &[]);
        self.result_of(Callee::Fn(symbol), words, to).map(Some)
    }

    /// The word that `as i64` gives for something that is neither, as a number of 128 bits.
    pub(super) fn wide_of_word(&mut self, from: Ty, word: Expr) -> Vec<Expr> {
        let from = match from {
            Ty::Bool | Ty::Char | Ty::Int(_) => from,
            _ => Ty::I64,
        };
        self.widened(from, word)
    }

    /// `x.try_into()` where one of the types has 128 bits: the words of a `result`.
    pub(super) fn wide_tried(&mut self, a: &'a Node, from: Ty, to: Ty, ty: Ty) -> R<Vec<Expr>> {
        let mut words = self.value_of(a, from)?;
        if let [word] = words.as_mut_slice() {
            let word = std::mem::replace(word, Expr::Const(0));
            words = self.widened(from, word);
        }
        self.hold_all(&mut words);
        let is_signed = match from {
            U128 | U64 => false,
            I128 | Ty::I64 => true,
            Ty::Int(kind) => kind.is_signed(),
            _ => false,
        };
        let (bits, to_signed) = match to {
            U128 => (128, false),
            I128 => (128, true),
            Ty::I64 => (64, true),
            Ty::Int(kind) => (i64::from(Whole::bits(kind)), kind.is_signed()),
            _ => return internal("no number to try"),
        };
        let mut all = words.clone();
        all.push(Expr::Const(i64::from(is_signed)));
        all.push(Expr::Const(bits));
        all.push(Expr::Const(i64::from(to_signed)));
        let beyond = self.runtime("__wide_beyond", all);
        let function = match to.is_wide() {
            true => "__tried_wide",
            false => {
                words.remove(0);
                "__tried_word"
            }
        };
        words.push(beyond);
        let symbol = self.symbol_of(function, Ty::leak_all(&[to]));
        self.result_of(Callee::Fn(symbol), words, ty)
    }

    // ---- loops ----------------------------------------------------------------

    /// `a..b` or `a..=b` as a list.
    pub(super) fn wide_range(&mut self, n: &'a Node, ty: Ty) -> R<Expr> {
        let mut words = self.value_of(&n.kids[0], ty)?;
        let to = self.after(&mut words, |s| s.value_of(&n.kids[1], ty))?;
        words.extend(to);
        words.push(Expr::Const(i64::from(n.val.contains('='))));
        Ok(self.library("__wide_range", Ty::leak_all(&[ty]), words))
    }

    /// What a loop from one number to another does before it starts and in each round, for the
    /// variable `i`: the condition, and the statements for the next round.
    pub(super) fn wide_steps(
        &mut self,
        ty: Ty,
        i: &Pair,
        to: Pair,
        is_through: bool,
    ) -> R<(Expr, Vec<Stmt>)> {
        let more = self.word_local();
        let less = Self::wide_less(ty, i.clone(), to.clone());
        let begins = match is_through {
            true => Self::wide_less(ty, to.clone(), i.clone()).negated(),
            false => less.clone(),
        };
        self.set(more, begins);
        // One past the end may be no number any more.
        let next = self.aside(|s| {
            if is_through {
                s.set(more, less.clone());
            }
            let one = [0, 1].map(Expr::Const);
            let sum = s.wide_sum(true, i.clone(), one);
            s.write(Place::Words(i.to_vec()), sum)?;
            if !is_through {
                s.set(more, less);
            }
            Ok(())
        })?;
        Ok((Expr::Get(more), next))
    }
}
