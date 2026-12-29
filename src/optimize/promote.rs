//! Blocks of the frame that nobody needs the address of become values: what several words were
//! returned in, or what a function was lent that is part of its caller now.

use super::graph::{Blk, Graph, Op, QuickMap, Val, NONE};

/// Larger ones stay in memory.
const MAX_WORDS: u32 = 64;

/// Something that gets values in several places, and the value it has in each block.
pub(super) struct Names {
    /// The value at the end of a block that gives one.
    pub(super) ends: QuickMap<(Blk, u32), Val>,
    starts: QuickMap<(Blk, u32), Val>,
}

impl Names {
    pub(super) fn new() -> Names {
        Names {
            ends: QuickMap::default(),
            starts: QuickMap::default(),
        }
    }

    pub(super) fn at_end(&mut self, g: &mut Graph, b: Blk, name: u32) -> Val {
        match self.ends.get(&(b, name)) {
            Some(v) => g.find(*v),
            None => self.at_start(g, b, name),
        }
    }

    /// The value a name has where a block starts. Where ways meet a new choice is made.
    pub(super) fn at_start(&mut self, g: &mut Graph, b: Blk, name: u32) -> Val {
        let mut b = b;
        let mut passed = Vec::new();
        let v = loop {
            if let Some(v) = self.starts.get(&(b, name)) {
                break g.find(*v);
            }
            passed.push(b);
            match g.blocks[b as usize].preds[..] {
                [] => break g.free(Op::Undef),
                [one] => match self.ends.get(&(one, name)) {
                    Some(v) => break g.find(*v),
                    None => b = one,
                },
                _ => break self.choice(g, b, name),
            }
        };
        for b in passed {
            self.starts.insert((b, name), v);
        }
        v
    }

    fn choice(&mut self, g: &mut Graph, b: Blk, name: u32) -> Val {
        g.phis.push(Vec::new());
        let at = g.phis.len() - 1;
        let phi = g.inst(Op::Phi(at as u32), [NONE; 3], b);
        // Known before what it chooses from: a loop leads back here.
        self.starts.insert((b, name), phi);
        let mut values = Vec::with_capacity(g.blocks[b as usize].preds.len());
        for i in 0..g.blocks[b as usize].preds.len() {
            let from = g.blocks[b as usize].preds[i];
            values.push(self.at_end(g, from, name));
        }
        let mut others = values.iter().filter(|v| **v != phi);
        let first = others.next().copied();
        if let (Some(one), true) = (first, others.all(|v| Some(*v) == first)) {
            g.replace(phi, one);
            self.starts.insert((b, name), one);
            return one;
        }
        g.phis[at] = values;
        g.blocks[b as usize].insts.insert(0, phi);
        phi
    }
}

/// The offset of the word an instruction reads or writes at an address in the frame.
fn word(g: &Graph, v: Val) -> Option<(u32, i32)> {
    let offset = match g.op(v) {
        Op::Load(offset) | Op::Store(offset) | Op::Poke(offset) => offset,
        Op::Len => 0,
        _ => return None,
    };
    match g.op(g.args(v)[0]) {
        Op::Frame(frame, first) => Some((frame, first + offset)),
        _ => None,
    }
}

/// True if there were such blocks.
pub(super) fn promote(g: &mut Graph) -> bool {
    let mut fits: Vec<bool> = g.frames.iter().map(|words| *words <= MAX_WORDS).collect();
    if !fits.contains(&true) {
        return false;
    }
    let order = g.order();
    let mut found = false;
    for b in &order {
        for v in &g.blocks[*b as usize].insts {
            let own = word(g, *v).filter(|(frame, at)| {
                let words = g.frames[*frame as usize] as i32;
                at % 8 == 0 && (0..words).contains(&(at / 8))
            });
            found |= own.is_some();
            let is_store = matches!(g.op(*v), Op::Store(_) | Op::Poke(_));
            let mut operand = 0;
            g.reads(*v, &mut |a| {
                if let Op::Frame(frame, _) = g.op(a) {
                    // The address itself, but not as the value that is stored.
                    let is_place = operand == 0 && own.is_some();
                    let is_known = is_place || operand > 0 && !is_store && own.is_some();
                    fits[frame as usize] &= is_known;
                }
                operand += 1;
            });
        }
        let last = g.end_reads(*b);
        if last != NONE {
            if let Op::Frame(frame, _) = g.op(last) {
                fits[frame as usize] = false;
            }
        }
    }
    if !found || !fits.contains(&true) {
        return false;
    }
    let mut first = Vec::with_capacity(g.frames.len());
    let mut count = 0;
    for words in &g.frames {
        first.push(count);
        count += words;
    }
    let name = |(frame, at): (u32, i32)| {
        fits[frame as usize].then(|| first[frame as usize] + at as u32 / 8)
    };
    let mut names = Names::new();
    for b in &order {
        for v in &g.blocks[*b as usize].insts {
            let is_store = matches!(g.op(*v), Op::Store(_) | Op::Poke(_));
            if let Some(name) = word(g, *v).filter(|_| is_store).and_then(name) {
                names.ends.insert((*b, name), g.args(*v)[1]);
            }
        }
    }
    for b in &order {
        let insts = std::mem::take(&mut g.blocks[*b as usize].insts);
        let mut here: QuickMap<u32, Val> = QuickMap::default();
        let mut stay = Vec::with_capacity(insts.len());
        for v in insts {
            let Some(name) = word(g, v).and_then(name) else {
                stay.push(v);
                continue;
            };
            if matches!(g.op(v), Op::Store(_) | Op::Poke(_)) {
                here.insert(name, g.args(v)[1]);
                continue;
            }
            let value = match here.get(&name) {
                Some(v) => g.find(*v),
                None => names.at_start(g, *b, name),
            };
            g.replace(v, value);
        }
        // Choices that were made for this block meanwhile come first.
        g.blocks[*b as usize].insts.extend(stay);
    }
    g.settle();
    true
}
