//! Leads a way past a decision that was made on it before.
//!
//! What a function returned that is part of its caller now is often looked at right away: it
//! says `some` or `none` in one block, and the next one asks which. A way on which the answer
//! is known goes on where the answer leads.

use super::fold::{is_comparison, Simple};
use super::graph::{Blk, End, Graph, Op, Val, NONE};
use super::promote::Names;
use super::simplify::drop_way;

/// Every one of them takes a look at the whole function.
const MAX_THREADED: usize = 200;
const MAX_INSTS: usize = 20_000;

/// A block that does nothing but decide.
struct Decision {
    at: Blk,
    /// The choices that are made at its start.
    phis: Vec<(Val, u32)>,
    /// The comparison, if there is one, with the choice it is about.
    asks: Option<(Val, usize)>,
    /// Where each way goes on.
    ways: Vec<Option<Blk>>,
}

/// The choices at the start of a block, and the instruction after them, if there is one.
type Choices = (Vec<(Val, u32)>, Option<Val>);

/// The choices of a block, if it does nothing but make them and maybe compare one.
fn choices(g: &Graph, b: Blk) -> Option<Choices> {
    let insts = &g.blocks[b as usize].insts;
    let phis: Vec<(Val, u32)> = insts
        .iter()
        .map_while(|v| match g.op(*v) {
            Op::Phi(i) => Some((*v, i)),
            _ => None,
        })
        .collect();
    match insts[phis.len()..] {
        _ if phis.is_empty() => None,
        [] => Some((phis, None)),
        [one] => Some((phis, Some(one))),
        _ => None,
    }
}

fn decision(g: &mut Graph, at: Blk, starts: &[bool]) -> Option<Decision> {
    let End::Branch { cond, yes, no } = g.blocks[at as usize].end else {
        return None;
    };
    if yes == no || starts[at as usize] || starts[yes as usize] || starts[no as usize] {
        return None;
    }
    let preds = &g.blocks[at as usize].preds;
    let is_twice = |i: usize| preds[..i].contains(&preds[i]);
    if (0..preds.len()).any(is_twice) {
        return None;
    }
    let (phis, last) = choices(g, at)?;
    if last.is_some_and(|v| v != cond) {
        return None;
    }
    let about = match last {
        Some(v) => g.args(v)[0],
        None => cond,
    };
    let about = phis.iter().position(|(v, _)| *v == about)?;
    let mut ways = Vec::new();
    for i in 0..g.blocks[at as usize].preds.len() {
        let a = g.phis[phis[about].1 as usize][i];
        let answer = match last.map(|v| (g.op(v), g.args(v)[1])) {
            None => g.constant(a),
            Some((op, with)) => {
                let is_asked = matches!(op, Op::Bin(op) if is_comparison(op));
                if !is_asked || g.constant(a).is_none() || g.constant(with).is_none() {
                    None
                } else if let Simple::Is(v) = g.simple(op, [a, with, NONE]) {
                    g.constant(v)
                } else {
                    None
                }
            }
        };
        ways.push(answer.map(|c| if c != 0 { yes } else { no }));
    }
    Some(Decision {
        at,
        phis,
        asks: last.map(|v| (v, about)),
        ways,
    })
}

/// A block that only leads to a decision about one of its choices, so that its ways can be
/// told apart there.
fn leads_to_decision(g: &mut Graph, at: Blk, starts: &[bool]) -> Option<Decision> {
    let End::Jump(to) = g.blocks[at as usize].end else {
        return None;
    };
    if starts[at as usize] || starts[to as usize] {
        return None;
    }
    let (phis, None) = choices(g, at)? else {
        return None;
    };
    let preds = &g.blocks[at as usize].preds;
    let is_twice = |i: usize| preds[..i].contains(&preds[i]);
    if (0..preds.len()).any(is_twice) {
        return None;
    }
    let next = decision(g, to, starts)?;
    let about = match next.asks {
        Some((_, i)) => i,
        None => {
            let cond = g.end_reads(to);
            next.phis.iter().position(|(v, _)| *v == cond)?
        }
    };
    let way = g.blocks[to as usize].preds.iter().position(|p| *p == at)?;
    let a = g.phis[next.phis[about].1 as usize][way];
    let (_, own) = phis.iter().find(|(v, _)| *v == a)?;
    let is_known = g.phis[*own as usize]
        .iter()
        .any(|a| g.constant(*a).is_some());
    let count = g.blocks[at as usize].preds.len();
    is_known.then(|| Decision {
        at,
        phis,
        asks: None,
        ways: vec![Some(to); count],
    })
}

/// Lets the ways that know where they go on do that.
fn lead(g: &mut Graph, d: &Decision) {
    let depth = g.blocks[d.at as usize].depth;
    let named: Vec<Val> = d
        .phis
        .iter()
        .map(|(v, _)| *v)
        .chain(d.asks.map(|(v, _)| v))
        .collect();
    let mut names = Names::new();
    for (i, v) in named.iter().enumerate() {
        names.ends.insert((d.at, i as u32), *v);
    }
    for (way, to) in d.ways.iter().enumerate().rev() {
        let Some(to) = *to else {
            continue;
        };
        let from = g.blocks[d.at as usize].preds[way];
        // What the names stand for on this way.
        let mut values: Vec<Val> = d
            .phis
            .iter()
            .map(|(_, i)| g.phis[*i as usize][way])
            .collect();
        if d.asks.is_some() {
            let is_yes =
                matches!(g.blocks[d.at as usize].end, End::Branch { yes, .. } if yes == to);
            values.push(g.number(i64::from(is_yes)));
        }
        let between = g.block(depth);
        for (i, v) in values.iter().enumerate() {
            names.ends.insert((between, i as u32), *v);
        }
        let old = g.blocks[to as usize].preds.iter().position(|p| *p == d.at);
        for at in 0..g.blocks[to as usize].insts.len() {
            let Op::Phi(i) = g.op(g.blocks[to as usize].insts[at]) else {
                break;
            };
            let Some(old) = old else {
                break;
            };
            let v = g.phis[i as usize][old];
            let own = named.iter().position(|n| *n == v);
            g.phis[i as usize].push(own.map_or(v, |n| values[n]));
        }
        g.blocks[from as usize].end = match g.blocks[from as usize].end {
            End::Jump(_) => End::Jump(between),
            End::Branch { cond, yes, no } => {
                let turn = |b: Blk| if b == d.at { between } else { b };
                End::Branch {
                    cond,
                    yes: turn(yes),
                    no: turn(no),
                }
            }
            other => other,
        };
        g.blocks[between as usize].preds.push(from);
        g.jump(between, to);
        drop_way(g, d.at, way);
    }
    if g.blocks[d.at as usize].preds.is_empty() {
        for to in g.successors(d.at).collect::<Vec<Blk>>() {
            if let Some(way) = g.blocks[to as usize].preds.iter().position(|p| *p == d.at) {
                drop_way(g, to, way);
            }
        }
        g.blocks[d.at as usize].end = End::Never;
        g.blocks[d.at as usize].insts.clear();
    }
    rename(g, d.at, &named, &mut names);
}

/// Everyone who reads one of the names outside of the block gets what it stands for there.
fn rename(g: &mut Graph, at: Blk, named: &[Val], names: &mut Names) {
    let least = named.iter().copied().min().unwrap_or(0);
    let name = |v: Val| match v >= least {
        true => named.iter().position(|n| *n == v),
        false => None,
    };
    let order: Vec<Blk> = (0..g.blocks.len() as Blk).collect();
    // First who, then what: new choices read the right values already.
    let mut readers: Vec<(Blk, Val)> = Vec::new();
    for b in order.iter().filter(|b| **b != at) {
        for v in &g.blocks[*b as usize].insts {
            let mut reads = false;
            g.reads(*v, &mut |a| reads |= name(a).is_some());
            if let Some(f) = g.fault(*v) {
                reads |= name(f.line).is_some() || name(f.site).is_some();
            }
            if reads {
                readers.push((*b, *v));
            }
        }
    }
    for (b, v) in readers {
        match g.op(v) {
            Op::Phi(i) => {
                for way in 0..g.phis[i as usize].len() {
                    if let Some(n) = name(g.phis[i as usize][way]) {
                        let from = g.blocks[b as usize].preds[way];
                        g.phis[i as usize][way] = names.at_end(g, from, n as u32);
                    }
                }
            }
            Op::Call(i) => {
                for k in 0..g.calls[i as usize].1.len() {
                    if let Some(n) = name(g.calls[i as usize].1[k]) {
                        g.calls[i as usize].1[k] = names.at_start(g, b, n as u32);
                    }
                }
            }
            _ => {
                for k in 0..3 {
                    if let Some(n) = name(g.args(v)[k]) {
                        g.insts[v as usize].args[k] = names.at_start(g, b, n as u32);
                    }
                }
                if let Op::InRange(i) | Op::NotZero(i) = g.op(v) {
                    let fault = g.faults[i as usize];
                    if let Some(n) = name(fault.line) {
                        g.faults[i as usize].line = names.at_start(g, b, n as u32);
                    }
                    if let Some(n) = name(fault.site) {
                        g.faults[i as usize].site = names.at_start(g, b, n as u32);
                    }
                }
            }
        }
    }
    for b in order.into_iter().filter(|b| *b != at) {
        let last = g.end_reads(b);
        if let Some(n) = name(last).filter(|_| last != NONE) {
            let own = names.at_start(g, b, n as u32);
            if let End::Branch { cond: v, .. } | End::Return(v) = &mut g.blocks[b as usize].end {
                *v = own;
            }
        }
    }
}

/// True if a way was led past a decision.
pub(super) fn thread(g: &mut Graph) -> bool {
    if g.insts.len() > MAX_INSTS {
        return false;
    }
    let mut starts = vec![false; g.blocks.len()];
    for l in &g.loops {
        starts[l.first as usize] = true;
    }
    let mut count = 0;
    for b in g.order() {
        if count == MAX_THREADED {
            break;
        }
        // Blocks that were made meanwhile start no loop.
        starts.resize(g.blocks.len(), false);
        let found = decision(g, b, &starts)
            .filter(|d| d.ways.iter().any(Option::is_some))
            .or_else(|| leads_to_decision(g, b, &starts));
        if let Some(d) = found {
            lead(g, &d);
            // The next one looks for the names of values as they are written.
            g.settle();
            count += 1;
        }
    }
    count > 0
}
