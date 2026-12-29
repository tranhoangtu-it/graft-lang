//! Takes what is the same in every round out of a loop.
//!
//! What can neither fail nor be seen is worked out before the loop wherever it stands. A look
//! at memory and a check have to be sure that the loop would have done them: they are taken
//! out only as long as nothing in the first round could have gone another way before.
//!
//! What other threads change is read with `Op::Atomic`, which stays where it is, and nothing
//! that was read before it counts as known after it. So a loop that only waits reads again in
//! every round, and whoever saw a flag also sees what was written before the flag.

use super::graph::{Blk, End, Graph, Loop, Op, Target, Val, NONE};
use super::memory::Writes;
use super::units::{routine_writes, Units};
use crate::ir::Bin;

/// What a loop writes to.
#[derive(Default)]
struct Stores {
    /// By calls and stores to anywhere.
    all: Writes,
    /// The addresses of single words and bytes: what is before the offset, and the offset.
    places: Vec<(Val, i32, i32)>,
}

/// The blocks of a loop in order; empty for one that never starts over.
fn members(g: &Graph, l: Loop, order: &[Blk]) -> Vec<Blk> {
    let mut is_in = vec![false; g.blocks.len()];
    is_in[l.first as usize] = true;
    let preds = &g.blocks[l.first as usize].preds;
    let mut pending: Vec<Blk> = preds.iter().copied().filter(|p| *p != l.before).collect();
    while let Some(b) = pending.pop() {
        if !std::mem::replace(&mut is_in[b as usize], true) {
            pending.extend(&g.blocks[b as usize].preds);
        }
    }
    let is_sound = g.blocks[l.before as usize].end == End::Jump(l.first) && !is_in[0];
    let all = order.iter().copied().filter(|b| is_in[*b as usize]);
    if is_sound && preds.len() > 1 && preds.contains(&l.before) {
        all.collect()
    } else {
        Vec::new()
    }
}

fn stores(g: &Graph, units: &Units, blocks: &[Blk]) -> Stores {
    let mut found = Stores::default();
    for b in blocks {
        for v in &g.blocks[*b as usize].insts {
            let base = g.args(*v)[0];
            let writes = match g.op(*v) {
                Op::Store(at) => {
                    found.places.push((base, at, 8));
                    Writes::Nothing
                }
                Op::StoreByte(at) => {
                    found.places.push((base, at, 1));
                    Writes::Nothing
                }
                // Other threads can have written anything meanwhile.
                Op::Poke(_) | Op::Atomic(_) => Writes::Anything,
                Op::Fill { .. } => Writes::Values,
                Op::Call(i) => match g.calls[i as usize].0 {
                    Target::Unit(unit) | Target::Lambda(unit) => units.all[unit as usize].writes,
                    Target::Runtime(rt) => routine_writes(rt),
                    _ => Writes::Anything,
                },
                _ => Writes::Nothing,
            };
            found.all = found.all.max(writes);
        }
    }
    found
}

/// The block of the frame an address is in.
fn block_of(g: &Graph, v: Val) -> Option<u32> {
    let [a, b, _] = g.args(v);
    match g.op(v) {
        Op::Frame(frame, _) => Some(frame),
        Op::Scaled(_) => block_of(g, a),
        Op::Bin(Bin::Add) => block_of(g, a).or_else(|| block_of(g, b)),
        _ => None,
    }
}

/// Whether the loop can change what is loaded.
fn is_changed(g: &Graph, stores: &Stores, v: Val) -> bool {
    let base = g.args(v)[0];
    if matches!(g.op(base), Op::Symbol(i) if g.symbols[i as usize].is_fixed()) {
        return false;
    }
    let (at, size) = match g.op(v) {
        Op::Len => return stores.all == Writes::Anything,
        Op::Load(at) => (at, 8),
        Op::LoadByte(at) => (at, 1),
        _ => return true,
    };
    stores.all != Writes::Nothing
        || stores.places.iter().any(|(other, from, bytes)| {
            if *other == base {
                return at < from + bytes && *from < at + size;
            }
            match (block_of(g, base), block_of(g, *other)) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            }
        })
}

pub(super) fn hoist(g: &mut Graph, units: &Units) {
    let order = g.order();
    for l in g.loops.clone() {
        let blocks = members(g, l, &order);
        if blocks.is_empty() {
            continue;
        }
        let mut is_in = vec![false; g.blocks.len()];
        for b in &blocks {
            is_in[*b as usize] = true;
        }
        let stores = stores(g, units, &blocks);
        // The way of the first round, as far as it is the only one.
        let mut sure = Vec::new();
        let mut at = l.first;
        while !sure.contains(&at) {
            sure.push(at);
            match g.blocks[at as usize].end {
                End::Jump(to) if is_in[to as usize] && g.blocks[to as usize].preds.len() == 1 => {
                    at = to;
                }
                _ => break,
            }
        }
        // Whether a look at memory still comes first, and whether nothing has been done yet.
        let (mut may_look, mut is_quiet) = (true, true);
        for b in blocks {
            let is_sure = sure.contains(&b);
            let mut taken = Vec::new();
            let insts = std::mem::take(&mut g.blocks[b as usize].insts);
            let mut left = Vec::with_capacity(insts.len());
            for v in insts {
                let op = g.op(v);
                let is_outside = |a: Val| {
                    a == NONE || g.op(a).is_free() || !is_in[g.insts[a as usize].block as usize]
                };
                let is_same = !matches!(op, Op::Phi(_) | Op::Call(_))
                    && g.args(v).into_iter().all(is_outside);
                let goes = is_same
                    && match op {
                        Op::Load(_) | Op::LoadByte(_) | Op::Len => {
                            // An address that was reckoned out is only good after its check.
                            let [base, guard, _] = g.args(v);
                            let is_known = !matches!(g.op(base), Op::Scaled(_) | Op::Bin(_))
                                || guard != NONE && g.op(guard) != Op::Undef;
                            is_sure && may_look && is_known && !is_changed(g, &stores, v)
                        }
                        Op::InRange(_) | Op::NotZero(_) => {
                            let fault = g.fault(v);
                            is_sure
                                && is_quiet
                                && fault.is_some_and(|f| is_outside(f.line) && is_outside(f.site))
                        }
                        op => op.is_pure(),
                    };
                if goes {
                    g.insts[v as usize].block = l.before;
                    taken.push(v);
                    continue;
                }
                if op.writes() {
                    (may_look, is_quiet) = (may_look && !matches!(op, Op::Call(_)), false);
                }
                is_quiet &= !op.is_check();
                left.push(v);
            }
            g.blocks[b as usize].insts = left;
            g.blocks[l.before as usize].insts.extend(taken);
        }
    }
}
