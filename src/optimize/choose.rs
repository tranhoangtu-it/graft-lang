//! Chooses between two values without a jump where the ways there have next to nothing to do.
//! A jump that goes this way and that costs more than what both ways take together.

use super::graph::{Blk, End, Graph, Op, Val, NONE};
use super::select::takes_points;
use super::simplify::drop_way;

/// So many operations may be done for nothing.
const MAX_IDLE: usize = 2;
/// So many values may be chosen at once.
const MAX_CHOSEN: usize = 2;

/// Whether everything in the block can be done in any case.
fn is_cheap(g: &Graph, b: Blk) -> bool {
    let insts = &g.blocks[b as usize].insts;
    insts.len() <= MAX_IDLE
        && insts.iter().all(|v| match g.op(*v) {
            Op::Bin(op) => !takes_points(op),
            Op::Div {
                remainder: false, ..
            } => {
                let by = g.constant(g.args(*v)[1]);
                by.is_some_and(|c| c > 1 && c.count_ones() == 1)
            }
            Op::Un(op) => !matches!(
                op,
                crate::ir::Un::Sqrt | crate::ir::Un::ToFloat | crate::ir::Un::ToInt
            ),
            Op::Scaled(_) => true,
            _ => false,
        })
}

/// The values some instruction takes as numbers with a point, and those that are ones.
fn points(g: &Graph, order: &[Blk]) -> Vec<bool> {
    let mut is_point = vec![false; g.insts.len()];
    for b in order {
        for v in &g.blocks[*b as usize].insts {
            let takes = match g.op(*v) {
                Op::Bin(op) => takes_points(op),
                Op::Un(op) => op == crate::ir::Un::Sqrt || op == crate::ir::Un::FNeg,
                _ => false,
            };
            if takes {
                is_point[*v as usize] = true;
                g.reads(*v, &mut |a| is_point[a as usize] = true);
            }
        }
    }
    is_point
}

/// True if there was something to choose between.
pub(super) fn choose(g: &mut Graph) -> bool {
    let mut found = false;
    let order = g.order();
    let is_point = points(g, &order);
    // Inner ones first, so that a chain of them can go one after the other.
    for b in order.into_iter().rev() {
        let End::Branch { cond, yes, no } = g.blocks[b as usize].end else {
            continue;
        };
        // A way of its own that leads where the other one goes as well.
        let side = |g: &Graph, s: Blk| {
            let block = &g.blocks[s as usize];
            match block.end {
                End::Jump(to) if block.preds.len() == 1 && is_cheap(g, s) => Some(to),
                _ => None,
            }
        };
        let (to_yes, to_no) = (side(g, yes), side(g, no));
        let (to, sides) = match (to_yes, to_no) {
            (Some(a), Some(b)) if a == b => (a, [Some(yes), Some(no)]),
            (Some(a), _) if a == no => (a, [Some(yes), None]),
            (_, Some(b)) if b == yes => (b, [None, Some(no)]),
            _ => continue,
        };
        let way = |g: &Graph, side: Option<Blk>| {
            let from = side.unwrap_or(b);
            g.blocks[to as usize].preds.iter().position(|p| *p == from)
        };
        let (Some(one), Some(other)) = (way(g, sides[0]), way(g, sides[1])) else {
            continue;
        };
        if to == b || one == other {
            continue;
        }
        let mut chosen: Vec<(u32, Val, Val)> = Vec::new();
        for v in &g.blocks[to as usize].insts {
            let Op::Phi(i) = g.op(*v) else {
                break;
            };
            let (x, y) = (g.phis[i as usize][one], g.phis[i as usize][other]);
            if x != y {
                let is_whole = ![*v, x, y]
                    .iter()
                    .any(|v| is_point.get(*v as usize) == Some(&true));
                chosen.push((if is_whole { i } else { NONE }, x, y));
            }
        }
        if chosen.is_empty() || chosen.len() > MAX_CHOSEN || chosen.iter().any(|c| c.0 == NONE) {
            continue;
        }
        for s in sides.into_iter().flatten() {
            for v in std::mem::take(&mut g.blocks[s as usize].insts) {
                g.insts[v as usize].block = b;
                g.blocks[b as usize].insts.push(v);
            }
        }
        for (i, x, y) in chosen {
            let v = g.inst(Op::Select, [cond, x, y], b);
            g.blocks[b as usize].insts.push(v);
            g.phis[i as usize][one] = v;
        }
        // One of the two ways stays and comes from the block itself.
        g.blocks[to as usize].preds[one] = b;
        drop_way(g, to, other);
        g.blocks[b as usize].end = End::Jump(to);
        found = true;
    }
    found
}
