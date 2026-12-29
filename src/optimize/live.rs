//! From where to where in the code each value is still needed.
//!
//! Every instruction has four places in a row: it reads at the first, a call spoils registers
//! at the second, and what it gives is there from the third on. A block has such a group of
//! its own before its first instruction, where a `Phi` gets its value, and one at its end.

use super::graph::{Blk, Graph, Op, Val, NONE};
use super::select::Shape;

pub(super) type Span = (u32, u32);

const STEP: u32 = 4;
pub(super) const SPOILS: u32 = 1;
const GIVES: u32 = 2;

pub(super) struct Lives {
    /// The spans of each value, in order and apart from each other.
    pub(super) spans: Vec<Vec<Span>>,
    /// How much it costs when it has no register.
    pub(super) weight: Vec<f32>,
    /// Where the calls are, and whether that is a place the program seldom gets to.
    pub(super) calls: Vec<(u32, Val, bool)>,
}

/// Calls `f` for every value that is read from its own place when `v` is worked out: a part of
/// the instruction reads what it is made of.
pub(super) fn sources(g: &Graph, shape: &Shape, v: Val, f: &mut impl FnMut(Val)) {
    g.reads(v, &mut |a| source(g, shape, a, f));
}

pub(super) fn source(g: &Graph, shape: &Shape, a: Val, f: &mut impl FnMut(Val)) {
    if shape.folded[a as usize] {
        // Not a closure that hands on itself, which would have no end as a type.
        let mut parts = [NONE; 3];
        let mut count = 0;
        g.reads(a, &mut |part| {
            parts[count] = part;
            count += 1;
        });
        for part in &parts[..count] {
            let f: &mut dyn FnMut(Val) = f;
            source_of_part(g, shape, *part, f);
        }
    } else if !g.op(a).is_free() {
        f(a);
    }
}

fn source_of_part(g: &Graph, shape: &Shape, a: Val, f: &mut dyn FnMut(Val)) {
    source(g, shape, a, &mut |v| f(v));
}

/// What a use in a block is worth.
fn worth(depth: u32, is_cold: bool) -> f32 {
    match is_cold {
        true => 0.01,
        false => 10f32.powi(depth.min(5) as i32),
    }
}

struct Walk<'a> {
    g: &'a Graph,
    /// Where each block starts, and where its last group is.
    from: Vec<u32>,
    to: Vec<u32>,
    /// Where each value is given.
    given: Vec<u32>,
    lives: Lives,
    /// The last value that was found to be needed at the end of a block.
    needed: Vec<Val>,
    pending: Vec<Blk>,
}

impl Walk<'_> {
    /// `v` is read at `at` in block `b`.
    fn read(&mut self, v: Val, b: Blk, at: u32) {
        let home = self.g.insts[v as usize].block;
        let given = self.given[v as usize];
        if home == b && given <= at {
            self.lives.spans[v as usize].push((given, at + 1));
            return;
        }
        self.lives.spans[v as usize].push((self.from[b as usize], at + 1));
        self.pending.push(b);
        while let Some(b) = self.pending.pop() {
            for i in 0..self.g.blocks[b as usize].preds.len() {
                let p = self.g.blocks[b as usize].preds[i];
                if std::mem::replace(&mut self.needed[p as usize], v) == v {
                    continue;
                }
                let end = self.to[p as usize] + STEP;
                if p == home {
                    self.lives.spans[v as usize].push((given, end));
                } else {
                    self.lives.spans[v as usize].push((self.from[p as usize], end));
                    self.pending.push(p);
                }
            }
        }
    }
}

pub(super) fn lives(g: &Graph, shape: &Shape) -> Lives {
    let mut walk = Walk {
        g,
        from: vec![0; g.blocks.len()],
        to: vec![0; g.blocks.len()],
        given: vec![0; g.insts.len()],
        lives: Lives {
            spans: vec![Vec::new(); g.insts.len()],
            weight: vec![0.0; g.insts.len()],
            calls: Vec::new(),
        },
        needed: vec![NONE; g.blocks.len()],
        pending: Vec::new(),
    };
    // Who is read where, so that all uses of a value come one after the other.
    let mut reads: Vec<(Val, Blk, u32)> = Vec::new();
    let mut at = 0;
    for b in &shape.order {
        let block = &g.blocks[*b as usize];
        let own = worth(block.depth, shape.is_cold[*b as usize]);
        walk.from[*b as usize] = at;
        for v in &block.insts {
            let given = match g.op(*v) {
                // They get their values before the block starts.
                Op::Phi(_) | Op::Param(_) | Op::Env => walk.from[*b as usize],
                _ if shape.folded[*v as usize] => continue,
                _ => {
                    at += STEP;
                    at + GIVES
                }
            };
            walk.given[*v as usize] = given;
            walk.lives.weight[*v as usize] += own;
            if let Op::Phi(_) = g.op(*v) {
                continue;
            }
            if let Op::Call(_) = g.op(*v) {
                let is_cold = shape.is_cold[*b as usize];
                walk.lives.calls.push((at, *v, is_cold));
            }
            sources(g, shape, *v, &mut |a| {
                walk.lives.weight[a as usize] += own;
                reads.push((a, *b, at));
            });
            if let Some(fault) = g.fault(*v) {
                for a in [fault.line, fault.site] {
                    if !g.op(a).is_free() {
                        reads.push((a, *b, at));
                    }
                }
            }
        }
        at += STEP;
        walk.to[*b as usize] = at;
        let last = g.end_reads(*b);
        if last != NONE {
            source(g, shape, last, &mut |a| {
                walk.lives.weight[a as usize] += own;
                reads.push((a, *b, at));
            });
        }
        for to in g.successors(*b) {
            let way = g.blocks[to as usize].preds.iter().position(|p| p == b);
            let phis = g.blocks[to as usize].insts.iter();
            for phi in phis.map_while(|v| match g.op(*v) {
                Op::Phi(i) => Some(i),
                _ => None,
            }) {
                let Some(a) = way.map(|w| g.phis[phi as usize][w]) else {
                    continue;
                };
                if !g.op(a).is_free() {
                    walk.lives.weight[a as usize] += own;
                    reads.push((a, *b, at));
                }
            }
        }
        at += STEP;
    }
    reads.sort_unstable();
    for (v, b, at) in reads {
        walk.read(v, b, at);
    }
    walk.lives.spans.iter_mut().for_each(join);
    walk.lives
}

/// Adds spans that have no place in common with the others.
pub(super) fn absorb(spans: &mut Vec<Span>, more: &[Span]) {
    for (start, end) in more {
        let at = spans.partition_point(|s| s.0 < *start);
        let touches_next = spans.get(at).is_some_and(|s| s.0 == *end);
        match at
            .checked_sub(1)
            .filter(|before| spans[*before].1 == *start)
        {
            Some(before) if touches_next => {
                spans[before].1 = spans[at].1;
                spans.remove(at);
            }
            Some(before) => spans[before].1 = *end,
            None if touches_next => spans[at].0 = *start,
            None => spans.insert(at, (*start, *end)),
        }
    }
}

/// Puts spans in order, and those that touch into one.
fn join(spans: &mut Vec<Span>) {
    if spans.len() < 2 {
        return;
    }
    spans.sort_unstable();
    let mut last = 0;
    for i in 1..spans.len() {
        if spans[i].0 <= spans[last].1 {
            spans[last].1 = spans[last].1.max(spans[i].1);
        } else {
            last += 1;
            spans[last] = spans[i];
        }
    }
    spans.truncate(last + 1);
}

/// Whether two lists of spans have a place in common.
pub(super) fn overlap(a: &[Span], b: &[Span]) -> bool {
    // The shorter one looks its spans up in the longer one.
    let (few, many) = if a.len() < b.len() { (a, b) } else { (b, a) };
    let mut from = 0;
    for (start, end) in few {
        from += many[from..].partition_point(|s| s.1 <= *start);
        match many.get(from) {
            Some(s) if s.0 < *end => return true,
            Some(_) => {}
            None => return false,
        }
    }
    false
}
