//! What is known about how large numbers can be: from how they are made, from the conditions
//! that hold where they are used, and from the checks that were passed before. With that some
//! checks of indexes can't fail, and divisions get simpler.
//!
//! A number that starts far from the largest one there is and goes up in small steps is taken
//! never to get there: that would take years.

use super::fold::{opposite, swapped};
use super::graph::{Blk, End, Graph, Op, QuickMap, Val, NONE};
use super::simplify::Above;
use crate::ir::{Bin, Un};

type Span = (i64, i64);

const ALL: Span = (i64::MIN, i64::MAX);
/// More elements than memory can have.
const MAX_LEN: i64 = 1 << 60;
/// A number that goes up by more in every round could get around to the negative ones.
const MAX_STEP: i64 = 1 << 8;
const MAX_START: i64 = 1 << 62;
/// Constants up to this are added to lengths without a thought of the largest number.
const SMALL: i64 = 1 << 32;
/// How many questions lead to one another, and how many conditions are looked at.
const MAX_DEPTH: u32 = 6;
const MAX_ABOVE: usize = 24;

fn meet(a: Span, b: Span) -> Span {
    let both = (a.0.max(b.0), a.1.min(b.1));
    // Two sides that exclude each other: nothing gets here.
    if both.0 > both.1 {
        a
    } else {
        both
    }
}

struct Ranges<'a> {
    g: &'a Graph,
    above: Above,
    /// The blocks where a loop starts.
    starts: Vec<bool>,
    /// The checks each value passed as an index: the check and where it stands in its block.
    passed: QuickMap<Val, Vec<(Val, u32)>>,
    /// Where each instruction stands in its block.
    at: Vec<u32>,
    /// The questions that are not answered yet, which lead to themselves in a loop.
    open: Vec<Val>,
}

/// A place in a block: before the instruction with this number.
type Here = (Blk, u32);
const END: u32 = u32::MAX;

/// A value as another one plus a constant.
fn apart(g: &Graph, v: Val) -> (Val, i64) {
    if let Op::Bin(Bin::Add) = g.op(v) {
        let [a, b, _] = g.args(v);
        if let Some(c) = g.constant(b) {
            return (a, c);
        }
    }
    (v, 0)
}

impl Ranges<'_> {
    /// The conditions that hold in a block, the nearest first: `a op b`.
    fn conditions(&self, b: Blk) -> Vec<(Bin, Val, Val)> {
        let mut found = Vec::new();
        let mut b = b;
        for _ in 0..MAX_ABOVE {
            let above = self.above.next[b as usize];
            if above == b || above == NONE {
                break;
            }
            let is_only = self.g.blocks[b as usize].preds.len() == 1;
            if let (End::Branch { cond, yes, no }, true) =
                (self.g.blocks[above as usize].end, is_only)
            {
                if let (Op::Bin(op), true) = (self.g.op(cond), yes != no) {
                    let op = if yes == b { Some(op) } else { opposite(op) };
                    let [x, y, _] = self.g.args(cond);
                    found.extend(op.map(|op| (op, x, y)));
                }
            }
            b = above;
        }
        found
    }

    fn is_passed(&self, (check, at): (Val, u32), here: Here) -> bool {
        let block = self.g.insts[check as usize].block;
        match block == here.0 {
            true => at < here.1,
            false => self.above.is_above(block, here.0),
        }
    }

    /// The least and the greatest number a value can be at a place.
    fn span(&mut self, v: Val, here: Here, depth: u32) -> Span {
        if let Some(c) = self.g.constant(v) {
            return (c, c);
        }
        if depth == 0 {
            return ALL;
        }
        let mut span = self.made(v, here, depth - 1);
        for (op, x, y) in self.conditions(here.0) {
            let (op, other) = match () {
                () if x == v => (Some(op), y),
                () if y == v => (swapped(op), x),
                () => continue,
            };
            if let Some(op) = op {
                let own = match self.g.constant(other) {
                    Some(c) => (c, c),
                    None => self.span(other, here, depth.min(3) - 1),
                };
                span = meet(span, side(op, own));
            }
        }
        if let Some(checks) = self.passed.get(&v).cloned() {
            for check in checks {
                if self.is_passed(check, here) {
                    let len = self.g.args(check.0)[1];
                    let len = self.span(len, here, depth.min(3) - 1);
                    span = meet(span, (0, if len.0 >= 0 { len.1 - 1 } else { MAX_LEN }));
                }
            }
        }
        span
    }

    /// What follows from how a value is made.
    fn made(&mut self, v: Val, here: Here, depth: u32) -> Span {
        let [a, b, c] = self.g.args(v);
        match self.g.op(v) {
            Op::Len => (0, MAX_LEN),
            Op::LoadByte(_) => (0, 255),
            Op::Bin(op) => {
                let (x, y) = (self.span(a, here, depth), self.span(b, here, depth));
                bin(op, x, y)
            }
            Op::Un(Un::Not) => (0, 1),
            Op::Un(Un::Neg) => match self.span(a, here, depth) {
                (i64::MIN, _) => ALL,
                (low, high) => (-high, -low),
            },
            Op::Div {
                remainder, signed, ..
            } => {
                let (x, y) = (self.span(a, here, depth), self.span(b, here, depth));
                let is_plain = x.0 >= 0 && y.0 > 0;
                match (remainder, signed) {
                    (true, _) if is_plain => (0, x.1.min(y.1 - 1)),
                    (false, _) if is_plain => (x.0 / y.1, x.1 / y.0),
                    (true, true) if y.0 > 0 => (1 - y.1, y.1 - 1),
                    (true, false) if y.0 > 0 => (0, y.1 - 1),
                    // The least is below 0 here. The greatest may be, and is then nearest to 0
                    // for the largest divisor.
                    (false, true) if y.0 > 0 => {
                        (x.0 / y.0, if x.1 < 0 { x.1 / y.1 } else { x.1 / y.0 })
                    }
                    _ => ALL,
                }
            }
            Op::Select => {
                let (x, y) = (self.span(b, here, depth), self.span(c, here, depth));
                (x.0.min(y.0), x.1.max(y.1))
            }
            Op::Phi(i) => self.chosen(v, i, depth),
            _ => ALL,
        }
    }

    /// A choice is one of its values, and in a loop maybe one that moves in one direction.
    fn chosen(&mut self, v: Val, phi: u32, depth: u32) -> Span {
        if self.open.contains(&v) {
            return ALL;
        }
        self.open.push(v);
        let g = self.g;
        let block = g.insts[v as usize].block;
        let mut span: Option<Span> = None;
        let (mut goes_up, mut goes_down) = (true, true);
        let mut is_moving = false;
        let mut most = 0;
        for (a, from) in g.phis[phi as usize]
            .iter()
            .zip(&g.blocks[block as usize].preds)
        {
            let (base, step) = apart(g, *a);
            if self.starts[block as usize] && base == v && (-MAX_STEP..=MAX_STEP).contains(&step) {
                goes_up &= step >= 0;
                goes_down &= step <= 0;
                most = most.max(step.abs());
                is_moving = true;
                // What the condition for another round says is known at the end of the last one.
                let last = self.span(*a, (*from, END), depth);
                span = Some(span.map_or(last, |s| (s.0.min(last.0), s.1.max(last.1))));
                continue;
            }
            let own = self.span(*a, (*from, END), depth);
            span = Some(span.map_or(own, |s| (s.0.min(own.0), s.1.max(own.1))));
        }
        let mut span = span.unwrap_or(ALL);
        if is_moving {
            // Where it starts is the end it moves away from.
            let mut start: Option<Span> = None;
            for (a, from) in g.phis[phi as usize]
                .iter()
                .zip(&g.blocks[block as usize].preds)
            {
                if apart(g, *a).0 != v {
                    let own = self.span(*a, (*from, END), depth);
                    start = Some(start.map_or(own, |s| (s.0.min(own.0), s.1.max(own.1))));
                }
            }
            if let Some(start) = start {
                if goes_up && (span.1 <= i64::MAX - MAX_STEP.min(most) || start.1 <= MAX_START) {
                    span.0 = span.0.max(start.0);
                }
                if goes_down && (span.0 >= i64::MIN + MAX_STEP.min(most) || start.0 >= -MAX_START) {
                    span.1 = span.1.min(start.1);
                }
            }
        }
        self.open.pop();
        span
    }

    /// Whether `x < y` holds for sure at a place, for a `y` that is the length of a list.
    fn is_less(&mut self, x: Val, y: Val, here: Here, depth: u32) -> bool {
        if depth == 0 {
            return false;
        }
        if let Some(len) = self.g.constant(y) {
            return self.span(x, here, MAX_DEPTH).1 < len;
        }
        let (own, by) = apart(self.g, x);
        // Whether the sums here stay what they seem to be.
        let far = self.span(own, here, 3);
        let above_least = far.0 > i64::MIN + 2 * SMALL;
        let below_most = far.1 < i64::MAX - 2 * SMALL;
        let is_small = |c: i64| (-SMALL..=SMALL).contains(&c);
        if !is_small(by) || by < 0 && !above_least {
            return false;
        }
        for (op, a, b) in self.conditions(here.0) {
            // As `a < b + more`.
            let (a, b, more) = match op {
                Bin::Lt => (a, b, 0),
                Bin::Le => (a, b, 1),
                Bin::Gt => (b, a, 0),
                Bin::Ge => (b, a, 1),
                _ => continue,
            };
            let ((a, plus), (b, less)) = (apart(self.g, a), apart(self.g, b));
            if a != own || b != y || !is_small(plus) || !is_small(less) {
                continue;
            }
            let fits = plus == 0 || plus > 0 && below_most || plus < 0 && above_least;
            if fits && by - plus + less + more <= 0 {
                return true;
            }
        }
        if let Some(checks) = self.passed.get(&own).cloned() {
            for check in checks {
                if by <= 0 && self.g.args(check.0)[1] == y && self.is_passed(check, here) {
                    return true;
                }
            }
        }
        // What is chosen is less when all it is chosen from is.
        let Op::Phi(i) = self.g.op(own) else {
            return false;
        };
        let block = self.g.insts[own as usize].block;
        let home = self.g.insts[y as usize].block;
        let is_before = self.above.is_above(home, block) && home != block;
        if by > 0 || !is_before || self.open.contains(&own) {
            return false;
        }
        self.open.push(own);
        let g = self.g;
        let mut ways = g.phis[i as usize]
            .iter()
            .zip(&g.blocks[block as usize].preds);
        let all = ways.all(|(a, from)| self.is_less(*a, y, (*from, END), depth - 1));
        self.open.pop();
        all
    }
}

/// What `v op other` says about `v` when `other` is in a span.
fn side(op: Bin, other: Span) -> Span {
    match op {
        Bin::Eq => other,
        Bin::Lt => (i64::MIN, other.1.saturating_sub(1)),
        Bin::Le => (i64::MIN, other.1),
        Bin::Gt => (other.0.saturating_add(1), i64::MAX),
        Bin::Ge => (other.0, i64::MAX),
        Bin::Ult if other.0 >= 0 => (0, other.1.saturating_sub(1)),
        Bin::Ule if other.0 >= 0 => (0, other.1),
        _ => ALL,
    }
}

fn bin(op: Bin, x: Span, y: Span) -> Span {
    let both = |low: Option<i64>, high: Option<i64>| match (low, high) {
        (Some(low), Some(high)) => (low, high),
        _ => ALL,
    };
    match op {
        Bin::Add => both(x.0.checked_add(y.0), x.1.checked_add(y.1)),
        Bin::Sub => both(x.0.checked_sub(y.1), x.1.checked_sub(y.0)),
        Bin::Mul | Bin::Shl => {
            let y = match op {
                Bin::Mul => y,
                _ if y.0 == y.1 && (0..62).contains(&y.0) => (1 << y.0, 1 << y.0),
                _ => return ALL,
            };
            let all = [
                x.0.checked_mul(y.0),
                x.0.checked_mul(y.1),
                x.1.checked_mul(y.0),
                x.1.checked_mul(y.1),
            ];
            match all {
                [Some(a), Some(b), Some(c), Some(d)] => {
                    (a.min(b).min(c).min(d), a.max(b).max(c).max(d))
                }
                _ => ALL,
            }
        }
        Bin::Shr if y.0 == y.1 && (0..64).contains(&y.0) => (x.0 >> y.0, x.1 >> y.0),
        Bin::Ushr if y.0 == y.1 && (1..64).contains(&y.0) => match x.0 >= 0 {
            true => (x.0 >> y.0, x.1 >> y.0),
            false => (0, (u64::MAX >> y.0) as i64),
        },
        Bin::And => match (x.0 >= 0, y.0 >= 0) {
            (true, true) => (0, x.1.min(y.1)),
            (true, false) => (0, x.1),
            (false, true) => (0, y.1),
            _ => ALL,
        },
        Bin::Or | Bin::Xor if x.0 >= 0 && y.0 >= 0 => {
            let bits = 64 - (x.1 | y.1).leading_zeros();
            (0, ((1u64 << bits.min(63)) - 1) as i64)
        }
        Bin::Eq | Bin::Ne | Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge => (0, 1),
        Bin::Ult | Bin::Ule | Bin::Ugt | Bin::Uge => (0, 1),
        Bin::FEq | Bin::FNe | Bin::FLt | Bin::FLe | Bin::FGt | Bin::FGe => (0, 1),
        _ => ALL,
    }
}

/// Takes out the checks that can't fail and simplifies the divisions of numbers that can't be
/// negative.
pub(super) fn narrow(g: &mut Graph) {
    let order = g.order();
    let mut at = vec![0; g.insts.len()];
    let mut passed: QuickMap<Val, Vec<(Val, u32)>> = QuickMap::default();
    let mut asked = Vec::new();
    for b in &order {
        for (i, v) in g.blocks[*b as usize].insts.iter().enumerate() {
            at[*v as usize] = i as u32;
            match g.op(*v) {
                Op::InRange(_) => {
                    asked.push(*v);
                    passed
                        .entry(g.args(*v)[0])
                        .or_default()
                        .push((*v, i as u32));
                }
                Op::Div { signed: true, .. } => asked.push(*v),
                _ => {}
            }
        }
    }
    if asked.is_empty() {
        return;
    }
    let mut starts = vec![false; g.blocks.len()];
    for l in &g.loops {
        starts[l.first as usize] = true;
    }
    let mut ranges = Ranges {
        g,
        above: Above::new(g, &order),
        starts,
        passed,
        at,
        open: Vec::new(),
    };
    let (mut fine, mut small) = (Vec::new(), Vec::new());
    for v in asked {
        let here = (ranges.g.insts[v as usize].block, ranges.at[v as usize]);
        let [a, b, _] = ranges.g.args(v);
        if let Op::Div { .. } = ranges.g.op(v) {
            let is_plain = ranges.span(b, here, MAX_DEPTH).0 > 0;
            if is_plain && ranges.span(a, here, MAX_DEPTH).0 >= 0 {
                small.push(v);
            }
        } else if ranges.is_less(a, b, here, MAX_DEPTH) && ranges.span(a, here, MAX_DEPTH).0 >= 0 {
            fine.push(v);
        }
    }
    for v in small {
        if let Op::Div { is_small, .. } = &mut g.insts[v as usize].op {
            *is_small = true;
        }
    }
    let nothing = g.free(Op::Undef);
    for v in fine {
        g.replace(v, nothing);
    }
    g.settle();
}
