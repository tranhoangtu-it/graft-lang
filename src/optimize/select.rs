//! Decides which values are part of the instruction that uses them, such as an address or a
//! comparison before a jump, which are kept as numbers with a point, and in which order the
//! blocks stand.

use super::fold::{is_comparison, swapped};
use super::graph::{Blk, End, Graph, Op, Target, Val, NONE};
use super::units::Units;
use crate::ir::{Bin, Un};

/// An address that this many instructions use is worked out by each of them.
const MAX_REPEATED: u32 = 2;

pub(super) struct Shape {
    /// The blocks as they stand in the code: those that lead to the end of the program last.
    pub(super) order: Vec<Blk>,
    pub(super) is_cold: Vec<bool>,
    /// Values that no instruction of their own works out.
    pub(super) folded: Vec<bool>,
    pub(super) floats: Vec<bool>,
}

pub(super) fn takes_points(op: Bin) -> bool {
    matches!(
        op,
        Bin::FAdd
            | Bin::FSub
            | Bin::FMul
            | Bin::FDiv
            | Bin::FEq
            | Bin::FNe
            | Bin::FLt
            | Bin::FLe
            | Bin::FGt
            | Bin::FGe
    )
}

fn gives_point(op: Op) -> bool {
    match op {
        Op::Bin(op) => takes_points(op) && !is_comparison(op),
        Op::Un(op) => matches!(op, Un::FNeg | Un::ToFloat | Un::Sqrt),
        _ => false,
    }
}

/// Puts a block on every way from one with two ways out to one with several ways in that
/// chooses between them, so that there is a place for what the choice takes.
fn split_ways(g: &mut Graph) {
    for b in 0..g.blocks.len() as Blk {
        let chooses = g.blocks[b as usize]
            .insts
            .first()
            .is_some_and(|v| matches!(g.op(*v), Op::Phi(_)));
        if !chooses || g.blocks[b as usize].preds.len() < 2 {
            continue;
        }
        for i in 0..g.blocks[b as usize].preds.len() {
            let from = g.blocks[b as usize].preds[i];
            let End::Branch { cond, yes, no } = g.blocks[from as usize].end else {
                continue;
            };
            let depth = g.blocks[from as usize].depth;
            let between = g.block(depth.min(g.blocks[b as usize].depth));
            g.blocks[between as usize].end = End::Jump(b);
            g.blocks[between as usize].preds.push(from);
            g.blocks[b as usize].preds[i] = between;
            let (yes, no) = if yes == b {
                (between, no)
            } else {
                (yes, between)
            };
            g.blocks[from as usize].end = End::Branch { cond, yes, no };
        }
    }
}

/// How the values are used.
struct Uses {
    count: Vec<u32>,
    /// How many of them only want the address.
    addresses: Vec<u32>,
    /// How many of them are a `Select` in the same block that asks whether it is true.
    asked: Vec<u32>,
    /// The last one that was found, or `NONE` for the end of a block.
    user: Vec<Val>,
    as_point: Vec<bool>,
    as_whole: Vec<bool>,
}

fn uses(g: &Graph, order: &[Blk]) -> Uses {
    let n = g.insts.len();
    let mut u = Uses {
        count: vec![0; n],
        addresses: vec![0; n],
        asked: vec![0; n],
        user: vec![NONE; n],
        as_point: vec![false; n],
        as_whole: vec![false; n],
    };
    for b in order {
        for v in &g.blocks[*b as usize].insts {
            let op = g.op(*v);
            g.reads(*v, &mut |a| {
                u.count[a as usize] += 1;
                u.user[a as usize] = *v;
            });
            let [a, second, _] = g.args(*v);
            match op {
                Op::Bin(op) => {
                    let to = match takes_points(op) {
                        true => &mut u.as_point,
                        false => &mut u.as_whole,
                    };
                    (to[a as usize], to[second as usize]) = (true, true);
                }
                Op::Un(op) => match op {
                    Un::FNeg | Un::ToInt | Un::Sqrt => u.as_point[a as usize] = true,
                    _ => u.as_whole[a as usize] = true,
                },
                Op::Load(_) | Op::LoadByte(_) | Op::Len => {
                    u.addresses[a as usize] += 1;
                    u.as_whole[a as usize] = true;
                }
                Op::Store(_) | Op::Poke(_) | Op::StoreByte(_) | Op::Fill { .. } => {
                    if !matches!(op, Op::Fill { .. }) {
                        u.addresses[a as usize] += 1;
                    }
                    u.as_whole[a as usize] = true;
                    if matches!(op, Op::StoreByte(_)) {
                        u.as_whole[second as usize] = true;
                    }
                }
                Op::Scaled(_) | Op::Div { .. } | Op::InRange(_) => {
                    (u.as_whole[a as usize], u.as_whole[second as usize]) = (true, true);
                }
                Op::Atomic(_) => {
                    for a in g.args(*v).into_iter().filter(|a| *a != NONE) {
                        u.as_whole[a as usize] = true;
                    }
                }
                Op::NotZero(_) => u.as_whole[a as usize] = true,
                Op::Select => {
                    u.as_whole[a as usize] = true;
                    u.asked[a as usize] += u32::from(g.insts[a as usize].block == *b);
                }
                _ => {}
            }
        }
        let last = g.end_reads(*b);
        if last != NONE {
            u.count[last as usize] += 1;
            u.user[last as usize] = NONE;
        }
    }
    u
}

/// Which values are numbers with a point. What is loaded or chosen is what its users want.
fn points(g: &Graph, order: &[Blk], uses: &Uses) -> Vec<bool> {
    let mut floats: Vec<bool> = g.insts.iter().map(|i| gives_point(i.op)).collect();
    let mut choices = Vec::new();
    for b in order {
        for v in &g.blocks[*b as usize].insts {
            let at = *v as usize;
            match g.op(*v) {
                Op::Load(_) | Op::Param(_) | Op::Call(_) => {
                    floats[at] = uses.as_point[at] && !uses.as_whole[at];
                }
                Op::Phi(_) | Op::Select => choices.push(*v),
                _ => {}
            }
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for v in &choices {
            let at = *v as usize;
            if uses.as_whole[at] {
                continue;
            }
            let mut wanted = uses.as_point[at] || floats[at];
            let is_choice = |a: Val| match g.op(*v) {
                Op::Select => a != g.args(*v)[0],
                _ => true,
            };
            g.reads(*v, &mut |a| wanted |= is_choice(a) && floats[a as usize]);
            if !wanted {
                continue;
            }
            changed |= !std::mem::replace(&mut floats[at], true);
            g.reads(*v, &mut |a| {
                let is_open = matches!(g.op(a), Op::Load(_) | Op::Phi(_) | Op::Select);
                if is_choice(a) && is_open && !uses.as_whole[a as usize] {
                    changed |= !std::mem::replace(&mut floats[a as usize], true);
                }
            });
        }
    }
    floats
}

/// Whether a comparison of the value with 0 only asks for some of its bits.
fn asks_for_bits(g: &Graph, v: Val) -> bool {
    match g.op(v) {
        Op::Bin(Bin::And) => true,
        // Nothing is left of a division by 8 when the last three bits are 0.
        Op::Div {
            remainder: true, ..
        } => {
            let by = g.constant(g.args(v)[1]);
            by.is_some_and(|c| c > 1 && c.count_ones() == 1 && i32::try_from(c).is_ok())
        }
        _ => false,
    }
}

/// Whether the instruction can read its operand `v` from memory.
fn reads_memory(g: &Graph, by: Val, v: Val, folded: &[bool]) -> bool {
    let [a, b, _] = g.args(by);
    let other = if a == v { b } else { a };
    if a == b || other != NONE && folded[other as usize] {
        return false;
    }
    match g.op(by) {
        Op::Bin(op) => match op {
            Bin::Shl | Bin::Shr | Bin::Ushr | Bin::High => false,
            // The first one can be the second as well.
            _ if a == v => swapped(op).is_some() && !(op == Bin::Mul && g.constant(b).is_some()),
            _ => true,
        },
        Op::InRange(_) => b == v,
        Op::Un(op) => matches!(op, Un::Sqrt | Un::ToInt),
        _ => false,
    }
}

/// Which blocks the program seldom gets to: those on the way to an error, and those where
/// something has to be done that is not usual.
fn cold(g: &Graph, units: &Units, order: &[Blk]) -> Vec<bool> {
    let is_seldom = |v: &Val| match g.op(*v) {
        Op::Call(i) => match g.calls[i as usize].0 {
            Target::Unit(unit) => units.all[unit as usize].is_seldom,
            _ => false,
        },
        _ => false,
    };
    let mut is_cold = vec![false; g.blocks.len()];
    for b in order.iter().rev() {
        let block = &g.blocks[*b as usize];
        is_cold[*b as usize] = block.insts.iter().any(is_seldom)
            || match block.end {
                End::Never => true,
                End::Return(_) => false,
                _ => g.successors(*b).all(|to| is_cold[to as usize]),
            };
    }
    for b in order {
        let preds = &g.blocks[*b as usize].preds;
        is_cold[*b as usize] |= !preds.is_empty() && preds.iter().all(|p| is_cold[*p as usize]);
    }
    is_cold[0] = false;
    is_cold
}

pub(super) fn shape(g: &mut Graph, units: &Units) -> Shape {
    split_ways(g);
    let mut order = g.order();
    let is_cold = cold(g, units, &order);
    order.sort_by_key(|b| is_cold[*b as usize]);
    if order.first() != Some(&0) {
        // The function starts with its first block, wherever that leads.
        order.retain(|b| *b != 0);
        order.insert(0, 0);
    }
    let uses = uses(g, &order);
    let floats = points(g, &order, &uses);
    let mut folded = vec![false; g.insts.len()];
    // How often memory was written to in the block before an instruction, and before its end.
    let mut writes = vec![0u32; g.insts.len()];
    for b in &order {
        let block = &g.blocks[*b as usize];
        let mut count = 0;
        for v in &block.insts {
            writes[*v as usize] = count;
            count += u32::from(g.op(*v).writes());
            let cond = g.args(*v)[0];
            let is_asked =
                g.op(*v) == Op::Select && uses.asked[cond as usize] == uses.count[cond as usize];
            let is_plain = |op: Bin| is_comparison(op) && !matches!(op, Bin::FEq | Bin::FNe);
            if is_asked && matches!(g.op(cond), Op::Bin(op) if is_plain(op)) {
                // The last one of those that ask decides from where on memory has to stay as it is.
                folded[cond as usize] = true;
                writes[cond as usize] = count;
            }
        }
        if let End::Branch { cond, .. } = block.end {
            let is_one = matches!(g.op(cond), Op::Bin(op) if is_comparison(op));
            if is_one && uses.count[cond as usize] == 1 && g.insts[cond as usize].block == *b {
                folded[cond as usize] = true;
                writes[cond as usize] = count;
            }
        }
    }
    let is_address = |v: Val| {
        let count = uses.count[v as usize];
        count == uses.addresses[v as usize] && (1..=MAX_REPEATED).contains(&count)
    };
    for b in &order {
        for v in &g.blocks[*b as usize].insts {
            folded[*v as usize] |= match g.op(*v) {
                Op::Scaled(_) => is_address(*v),
                Op::Bin(Bin::Add) => is_address(*v) && g.constant(g.args(*v)[1]).is_none(),
                _ => false,
            };
        }
    }
    for b in &order {
        for v in &g.blocks[*b as usize].insts {
            let user = uses.user[*v as usize];
            if uses.count[*v as usize] == 1 && user != NONE && asks_for_bits(g, *v) {
                let is_zero = g.constant(g.args(user)[1]) == Some(0);
                folded[*v as usize] = is_zero
                    && g.insts[user as usize].block == *b
                    && matches!(g.op(user), Op::Bin(Bin::Eq | Bin::Ne));
                continue;
            }
            let is_one = matches!(g.op(*v), Op::Load(_) | Op::Len) && uses.count[*v as usize] == 1;
            if !is_one || user == NONE || g.insts[user as usize].block != *b {
                continue;
            }
            // What is part of an address or of a question about bits comes from a register.
            let is_part = asks_for_bits(g, user)
                || folded[user as usize] && !matches!(g.op(user), Op::Bin(op) if is_comparison(op));
            folded[*v as usize] = !is_part
                && writes[user as usize] == writes[*v as usize]
                && reads_memory(g, user, *v, &folded);
        }
    }
    Shape {
        order,
        is_cold,
        folded,
        floats,
    }
}
