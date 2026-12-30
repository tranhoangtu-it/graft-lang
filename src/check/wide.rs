//! Numbers of 128 bits. They go together with no other numbers, as in Rust: what is an `i64` here
//! because nobody said otherwise would have wrapped around before it met one.

use crate::ast::{wide_value, Kind, Node};
use crate::types::{Ty, BIG, I128, U128};

use super::context::Cx;
use super::matches::literal;
use super::places::Looked;
use super::Checker;

/// Whether the node is made of whole numbers only, so that it can stand for one of 128 bits.
pub(super) fn is_literal(n: &Node) -> bool {
    match n.kind {
        Kind::Int => true,
        // One that needs all bits of a `u64` says so.
        Kind::Call => n.val == "to_u64" && n.kids[0].kind == Kind::Int && is_beyond(&n.kids[0]),
        Kind::Unary => is_literal(&n.kids[0]),
        Kind::Binary => {
            let is_kept = matches!(
                n.val.as_str(),
                "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "<<" | ">>"
            );
            is_kept && n.kids.iter().all(is_literal)
        }
        _ => false,
    }
}

/// Whether it is a literal that is no `i64`.
pub(super) fn is_large(n: &Node) -> bool {
    match n.kind {
        Kind::Int => is_beyond(n),
        Kind::Call => is_literal(n),
        Kind::Unary => is_large(&n.kids[0]),
        _ => false,
    }
}

fn is_beyond(n: &Node) -> bool {
    crate::ast::int_value(&n.val).is_none_or(|v| v < 0)
}

/// `-170141183460469231731687303715884105728`, whose digits alone are no `i128`.
pub(super) fn least<'a>(n: &'a Node, want: Option<Ty>, cx: &mut Cx<'a>) -> Option<Ty> {
    let number = &n.kids[0];
    let is_typed = number.kind == Kind::Call && number.val == "to_i128";
    let digits = if is_typed { &number.kids[0] } else { number };
    let is_it = n.val == "-" && digits.kind == Kind::Int && (is_typed || want == Some(I128));
    if !is_it || wide_value(&digits.val) != Some(1 << 127) {
        return None;
    }
    if is_typed {
        cx.note_target(number, "to_i128", &[]);
    }
    cx.note(number, I128);
    cx.note(digits, I128);
    Some(I128)
}

/// The type of `left op right` when one of the two has 128 bits and they go together.
pub(super) fn operation(op: &str, left: Ty, right: Ty) -> Option<Ty> {
    match op {
        "<<" | ">>" => {
            let counts = |t: Ty| t.is_whole() || t.is_wide() || t == Ty::Char;
            let is_one = left.is_wide() && counts(right) || left.is_whole() && right.is_wide();
            is_one.then_some(left)
        }
        _ if left != right || !left.is_wide() => None,
        "==" | "!=" | "<" | "<=" | ">" | ">=" => Some(Ty::Bool),
        _ => Some(left),
    }
}

/// The type a function `Name::try_from` makes, by the name of the type.
pub(super) fn made_by(owner: &str) -> Option<Ty> {
    match owner {
        "i64" => Some(Ty::I64),
        "u128" => Some(U128),
        "i128" => Some(I128),
        "char" => Some(Ty::Char),
        _ => crate::types::Whole::of_name(owner).map(Ty::Int),
    }
}

/// The number a literal pattern stands for, for a value of type `ty`.
pub(crate) fn number(n: &Node, ty: Ty) -> Option<Number> {
    if !ty.is_wide() {
        return literal(n).map(Number::of);
    }
    match n.kind {
        Kind::Int => {
            let v = wide_value(&n.val)?;
            Some(Number(ty == I128, v))
        }
        Kind::Unary => {
            let v = wide_value(&n.kids[0].val)?;
            Some(Number(ty == I128, v.wrapping_neg()))
        }
        _ => literal(n).map(|v| Number(ty == I128, i128::from(v) as u128)),
    }
}

/// A whole number by its bits, and whether the first one is a sign. All numbers of one type are
/// alike in that, so that two of them can be compared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Number(bool, pub(crate) u128);

impl Number {
    fn of(v: i64) -> Number {
        Number(true, i128::from(v) as u128)
    }

    fn order(self) -> u128 {
        self.1 ^ if self.0 { 1 << 127 } else { 0 }
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Number) -> Option<std::cmp::Ordering> {
        self.order().partial_cmp(&other.order())
    }
}

impl<'s> Checker<'s> {
    /// The type of a literal that is no `i64` nor a `u64`.
    pub(super) fn large_number(&mut self, n: &Node, want: Option<Ty>, cx: &Cx<'_>) -> Option<Ty> {
        let ty = match want {
            Some(ty @ (U128 | I128 | BIG)) => ty,
            None | Some(Ty::Infer(_) | Ty::Unkinded(_)) => U128,
            Some(ty) => {
                let msg = format!("this number is out of range for {}", ty.name());
                self.error(cx, "E0003", n, msg, None);
                return None;
            }
        };
        if ty == I128 && wide_value(&n.val).is_none_or(|v| v > i128::MAX as u128) {
            let msg = "this number is out of range for i128".to_string();
            self.error(cx, "E0003", n, msg, None);
            return None;
        }
        Some(ty)
    }

    /// `u64::try_from(x)` for a whole number or a character `x`, which is `x.try_into()`: what
    /// fits depends on the type it comes from as well.
    pub(super) fn tried_wide<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        let to = made_by(name.strip_suffix("::try_from")?)?;
        if n.kids.len() != 1 {
            return None;
        }
        let looked: Looked = match self.child(n, 0, cx, |c, a, cx| c.peel(a, None, cx)) {
            Some(looked) => looked,
            None => return Some(None),
        };
        let from = cx.resolve(looked.ty);
        let fits = match from {
            Ty::Char => !to.is_wide(),
            _ => from.is_whole() || from.is_wide() && to != Ty::Char,
        };
        if !fits {
            return None;
        }
        let sigs = self.sigs;
        let full = "std::try_into".to_string();
        let callee = super::calls::Callee {
            sig: sigs.function(&full)?,
            full,
            fits: true,
            of: None,
        };
        let error = sigs.error_of_reading(to, crate::projected::tried_from(from))?;
        let gives = Ty::with_args("result", &[to, error]);
        Some(self.call_function(n, "try_into", callee, Some(looked), Some(gives), cx))
    }

    /// The first argument of `u128::max(a, b)`, whose type is said by the name of the function
    /// alone. `Some(None)` for other types, which go together with the literals they meet.
    pub(super) fn of_wide_owner<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Looked>> {
        let owner = name.split_once("::").and_then(|(owner, _)| made_by(owner));
        let Some(ty) = owner.filter(|t| t.is_wide()) else {
            return Some(None);
        };
        self.child(n, 0, cx, |c, a, cx| {
            let looked = c.peel(a, Some(ty), cx)?;
            let got = cx.resolve(looked.ty);
            if got != ty {
                c.mismatch(cx, a, ty, got, "argument");
                return None;
            }
            Some(Some(looked))
        })
    }

    /// What is looked at in the place of the first part of `n`, an `i64` of which a type `to` is to
    /// be made, when that says only how it is made of one of 128 bits.
    pub(super) fn widened_for<'a>(
        &mut self,
        n: &'a Node,
        got: Ty,
        to: Ty,
        cx: &mut Cx<'a>,
    ) -> Option<Looked> {
        let known = |ty: Ty| self.sigs.conversion(ty, to).is_some();
        if !matches!(got, Ty::I64 | Ty::Unkinded(_)) || known(got) {
            return None;
        }
        let wide = [U128, I128].into_iter().find(|ty| known(*ty))?;
        self.child(n, 0, cx, |c, a, cx| match is_literal(a) {
            true => c.peel(a, Some(wide), cx),
            false => {
                c.mismatch(cx, a, wide, got, "argument");
                None
            }
        })
    }

    /// `(from..=to).contains(&x)` for numbers with a point, texts or values of any type: a range
    /// is a value only between two whole numbers, and one between two of 128 bits is the list of
    /// them all, so it is the comparison instead. `None` when that was said.
    pub(super) fn asked_of_range<'a>(&mut self, n: &'a Node, cx: &mut Cx<'a>) -> Option<()> {
        let range = &n.kids[0];
        if range.kind != Kind::Range || range.kids.len() != 2 || self.sigs.runtime {
            return Some(());
        }
        for i in 0..2 {
            if matches!(range.kids[i].kind, Kind::Int | Kind::Char) {
                continue;
            }
            let end = self.child(n, 0, cx, |c, range, cx| {
                c.child(range, i, cx, |c, end, cx| c.look(end, None, cx))
            })?;
            let ty = cx.resolve(end.ty);
            if ty.is_whole() || matches!(ty, Ty::Char | Ty::Infer(_)) {
                continue;
            }
            let better = crate::parser::compared(range, &n.kids[1]);
            let fix = better.map(|b| self.swap(cx, n, &b, "compare with both ends".to_string()));
            let msg = format!(
                "a range is a value only between two whole numbers, not between two of type `{}`; compare with both ends, as in `from <= x && x < to`",
                ty.name()
            );
            self.error(cx, "E0201", n, msg, fix);
            return None;
        }
        Some(())
    }

    /// The two ends of a range `s`, the first parts of it: numbers of one type, which may be one of
    /// 128 bits. Gives the type, which is that of the numbers between them as well.
    pub(super) fn both_ends<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) -> Ty {
        let is_char = s.kids.iter().take(2).any(|end| end.kind == Kind::Char);
        let mut ty = match is_char {
            true => Ty::Char,
            false => cx.written_number(None),
        };
        for i in 0..2 {
            self.child(s, i, cx, |c, x, cx| {
                let Some(got) = c.value(x, Some(ty), cx) else {
                    return;
                };
                let got = cx.resolve(got);
                if got == Ty::Char && ty != Ty::Char && i == 0 {
                    // From one character to another: characters, as they are in Rust.
                    ty = got;
                } else if got.is_wide() && !ty.is_wide() && (i == 0 || is_literal(&s.kids[0])) {
                    ty = got;
                } else if !c.goes_into(x, ty, got, cx) {
                    c.mismatch(cx, x, ty, got, "end of the range");
                } else if ty.is_whole() && got.is_whole() {
                    // An end without a kind takes that of the other.
                    ty = ty.with_whole(got);
                }
            });
        }
        ty = cx.resolve(ty);
        if let (Kind::Range, Ty::Unkinded(at)) = (s.kind, ty) {
            cx.in_ranges.push(at);
        }
        if ty.is_wide() && s.kids[0].ty.get() != Some(ty) {
            // What was taken for an `i64` before the other end was known.
            self.child(s, 0, cx, |c, x, cx| c.expect(x, ty, "end of the range", cx));
        }
        ty
    }
}
