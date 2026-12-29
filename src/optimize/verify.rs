//! Looks for mistakes of the passes in a debug build of the compiler: a value that is read
//! where it was not worked out on every way, or a choice that does not know all ways.

use super::graph::{Graph, Op, Val, NONE};
use super::simplify::Above;

/// What is wrong with the graph after `pass`, if anything.
pub(super) fn verify(g: &Graph, pass: &str) -> Result<(), String> {
    let order = g.order();
    let mut number = vec![usize::MAX; g.insts.len()];
    for b in &order {
        for (i, v) in g.blocks[*b as usize].insts.iter().enumerate() {
            if g.insts[*v as usize].block != *b {
                return wrong(pass, format!("v{v} is in b{b} and thinks it is elsewhere"));
            }
            number[*v as usize] = i;
        }
    }
    let above = Above::new(g, &order);
    let holds = |v: Val, b: u32, at: usize| {
        let home = g.insts[v as usize].block;
        let is_there = number[v as usize] != usize::MAX;
        is_there && above.is_above(home, b) && (home != b || number[v as usize] < at)
    };
    for b in &order {
        let block = &g.blocks[*b as usize];
        for (at, v) in block.insts.iter().enumerate() {
            let mut bad = NONE;
            if let Op::Phi(i) = g.op(*v) {
                let ways = &g.phis[i as usize];
                if ways.len() != block.preds.len() {
                    return wrong(pass, format!("v{v} in b{b} chooses from too few or many"));
                }
                for (a, from) in ways.iter().zip(&block.preds) {
                    if !g.op(*a).is_free() && !holds(*a, *from, usize::MAX) {
                        bad = *a;
                    }
                }
            } else {
                g.reads(*v, &mut |a| {
                    if !g.op(a).is_free() && !holds(a, *b, at) {
                        bad = a;
                    }
                });
            }
            if bad != NONE {
                return wrong(
                    pass,
                    format!("v{v} in b{b} reads v{bad}, which is not there"),
                );
            }
        }
        let last = g.end_reads(*b);
        if last != NONE && !g.op(last).is_free() && !holds(last, *b, usize::MAX) {
            return wrong(
                pass,
                format!("the end of b{b} reads v{last}, which is not there"),
            );
        }
        for to in g.successors(*b) {
            if !g.blocks[to as usize].preds.contains(b) {
                return wrong(pass, format!("b{to} does not know that b{b} leads to it"));
            }
        }
    }
    Ok(())
}

fn wrong(pass: &str, what: String) -> Result<(), String> {
    Err(format!("internal error: after {pass}: {what}"))
}
