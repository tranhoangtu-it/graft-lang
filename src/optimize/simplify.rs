//! Looks at the whole graph again when something about it has changed: constants that turned
//! up, ways that are never taken, values that are worked out twice.

use super::fold::Simple;
use super::graph::{Blk, End, Graph, Op, QuickMap, Val, NONE};

/// Which block has to be passed on every way to another one.
pub(super) struct Above {
    /// The last such block before each one; the first block is its own.
    pub(super) next: Vec<Blk>,
    /// The number of each block in the order.
    number: Vec<u32>,
}

impl Above {
    pub(super) fn new(g: &Graph, order: &[Blk]) -> Above {
        let mut number = vec![u32::MAX; g.blocks.len()];
        for (i, b) in order.iter().enumerate() {
            number[*b as usize] = i as u32;
        }
        let mut next = vec![NONE; g.blocks.len()];
        next[0] = 0;
        let mut changed = true;
        while changed {
            changed = false;
            for b in &order[1..] {
                let mut own = NONE;
                for p in &g.blocks[*b as usize].preds {
                    if next[*p as usize] == NONE {
                        continue;
                    }
                    let (mut x, mut y) = (*p, if own == NONE { *p } else { own });
                    while x != y {
                        match number[x as usize] > number[y as usize] {
                            true => x = next[x as usize],
                            false => y = next[y as usize],
                        }
                    }
                    own = x;
                }
                changed |= std::mem::replace(&mut next[*b as usize], own) != own;
            }
        }
        Above { next, number }
    }

    /// Whether every way to `b` leads through `a`.
    pub(super) fn is_above(&self, a: Blk, b: Blk) -> bool {
        let mut b = b;
        while self.number[b as usize] > self.number[a as usize] {
            b = self.next[b as usize];
        }
        a == b
    }
}

/// Takes ways out of the graph that start in blocks nothing leads to.
pub(super) fn prune(g: &mut Graph) -> Vec<Blk> {
    let order = g.order();
    let mut is_there = vec![false; g.blocks.len()];
    for b in &order {
        is_there[*b as usize] = true;
    }
    for b in &order {
        let gone = |g: &Graph, p: Blk| !is_there[p as usize] || !g.successors(p).any(|s| s == *b);
        for i in (0..g.blocks[*b as usize].preds.len()).rev() {
            if gone(g, g.blocks[*b as usize].preds[i]) {
                drop_way(g, *b, i);
            }
        }
    }
    order
}

/// Forgets way `i` into a block.
pub(super) fn drop_way(g: &mut Graph, b: Blk, i: usize) {
    g.blocks[b as usize].preds.remove(i);
    for at in 0..g.blocks[b as usize].insts.len() {
        let v = g.blocks[b as usize].insts[at];
        let Op::Phi(phi) = g.op(v) else {
            break;
        };
        g.phis[phi as usize].remove(i);
    }
}

/// One of the choices before `v` that chooses from the same values.
fn same_choice(g: &Graph, insts: &[Val], v: Val, phi: u32) -> Option<Val> {
    let before = insts.iter().take_while(|w| **w != v).copied();
    before
        .filter(|w| !g.is_replaced(*w))
        .find(|w| match g.op(*w) {
            Op::Phi(i) => g.phis[i as usize] == g.phis[phi as usize],
            _ => false,
        })
}

/// True if a way is gone, which can lead to more.
fn round(g: &mut Graph) -> bool {
    let order = prune(g);
    let above = Above::new(g, &order);
    let mut known: QuickMap<(Op, [Val; 3]), Val> = QuickMap::default();
    let mut lost_way = false;
    for b in &order {
        let insts = std::mem::take(&mut g.blocks[*b as usize].insts);
        for v in &insts {
            if let Op::Phi(i) = g.op(*v) {
                let mut one = NONE;
                let mut is_one = true;
                for at in 0..g.phis[i as usize].len() {
                    let a = g.phis[i as usize][at];
                    let a = g.find(a);
                    if a != *v && a != one {
                        is_one &= one == NONE;
                        one = a;
                    }
                }
                if is_one && one != NONE {
                    g.replace(*v, one);
                } else if let Some(same) = same_choice(g, &insts, *v, i) {
                    g.replace(*v, same);
                }
                continue;
            }
            let mut op = g.op(*v);
            let mut args = g.args(*v).map(|a| g.find(a));
            let old = (op, args);
            while op.is_pure() {
                match g.simple(op, args) {
                    Simple::Keep => break,
                    Simple::Is(other) => {
                        g.replace(*v, other);
                        break;
                    }
                    Simple::Become(other, others) => (op, args) = (other, others),
                }
            }
            if g.is_replaced(*v) {
                continue;
            }
            if op.is_free() {
                let free = g.free(op);
                g.replace(*v, free);
                continue;
            }
            if old != (op, args) || g.args(*v) != args {
                let inst = &mut g.insts[*v as usize];
                (inst.op, inst.args) = (op, args);
            }
            let key = match op {
                Op::InRange(_) => {
                    if let (Some(i), Some(len)) = (g.constant(args[0]), g.constant(args[1])) {
                        if (0..len).contains(&i) {
                            let nothing = g.free(Op::Undef);
                            g.replace(*v, nothing);
                            continue;
                        }
                    }
                    (Op::InRange(0), args)
                }
                Op::NotZero(_) => {
                    if g.constant(args[0]).is_some_and(|c| c != 0) {
                        let nothing = g.free(Op::Undef);
                        g.replace(*v, nothing);
                        continue;
                    }
                    (Op::NotZero(0), args)
                }
                _ if op.is_pure() => (op, args),
                _ => continue,
            };
            let first = known.get(&key).copied();
            let is_known = |first: &Val| above.is_above(g.insts[*first as usize].block, *b);
            match first.filter(is_known) {
                Some(first) => g.replace(*v, first),
                None => {
                    known.insert(key, *v);
                }
            }
        }
        g.blocks[*b as usize].insts = insts;
        if let End::Branch { cond, yes, no } = g.blocks[*b as usize].end {
            let cond = g.find(cond);
            let (cond, yes, no) = match g.op(cond) {
                Op::Un(crate::ir::Un::Not) => (g.args(cond)[0], no, yes),
                _ => (cond, yes, no),
            };
            let cond = g.find(cond);
            let end = match g.constant(cond) {
                Some(c) if yes != no => End::Jump(if c != 0 { yes } else { no }),
                _ => End::Branch { cond, yes, no },
            };
            lost_way |= matches!(end, End::Jump(_));
            g.blocks[*b as usize].end = end;
        }
    }
    g.settle();
    lost_way
}

/// More rounds find next to nothing.
const MAX_ROUNDS: usize = 4;

pub(super) fn simplify(g: &mut Graph) {
    for _ in 0..MAX_ROUNDS {
        if !round(g) {
            break;
        }
    }
    join(g);
    g.sweep();
}

/// Makes one block of two where nothing else leads from the first and to the second.
fn join(g: &mut Graph) {
    for b in prune(g) {
        while let End::Jump(to) = g.blocks[b as usize].end {
            if to == b || g.blocks[to as usize].preds.len() != 1 || !g.is_reached(b) {
                break;
            }
            for v in std::mem::take(&mut g.blocks[to as usize].insts) {
                if let Op::Phi(i) = g.op(v) {
                    let one = g.phis[i as usize][0];
                    g.replace(v, one);
                    continue;
                }
                g.insts[v as usize].block = b;
                g.blocks[b as usize].insts.push(v);
            }
            let end = std::mem::replace(&mut g.blocks[to as usize].end, End::Never);
            g.blocks[to as usize].preds.clear();
            g.blocks[b as usize].end = end;
            for next in g.successors(b).collect::<Vec<Blk>>() {
                for p in &mut g.blocks[next as usize].preds {
                    if *p == to {
                        *p = b;
                    }
                }
            }
            for l in &mut g.loops {
                if l.before == to {
                    l.before = b;
                }
            }
        }
    }
    g.settle();
}
