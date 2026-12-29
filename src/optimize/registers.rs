//! Gives every value a place: a register for as long as it is needed, or a word of the frame.
//!
//! Values that a `Phi` joins share a place where they can, so that nothing has to be moved
//! when a loop starts over. Then the values that are used most, for how long they last, choose
//! first. `rax`, `rcx`, `rdx`, `xmm0` and `xmm1` are left out: instructions work in them.

use std::collections::BTreeMap;

use super::graph::{Graph, Op, Target, Val, NONE};
use super::live::{absorb, overlap, Lives, Span, SPOILS};
use super::select::Shape;
use crate::asm::forms::Xmm;
use crate::asm::Reg;

/// Registers a call spoils, in the order of the arguments of a call and then the others.
pub(super) const SPOILED: [Reg; 6] = [Reg::Rdi, Reg::Rsi, Reg::R8, Reg::R9, Reg::R10, Reg::R11];
/// Registers a function gives back as it found them.
pub(super) const KEPT: [Reg; 6] = [Reg::Rbx, Reg::Rbp, Reg::R12, Reg::R13, Reg::R14, Reg::R15];
const WHOLES: usize = SPOILED.len() + KEPT.len();
/// `xmm2` to `xmm15`. A call spoils the first of them.
const FIRST_POINT: Xmm = 2;
const POINTS: usize = 14;
const SPOILED_POINTS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Loc {
    /// Nobody reads it.
    Nowhere,
    Reg(Reg),
    Point(Xmm),
    /// A word of the frame, by its number.
    Slot(u32),
}

pub(super) struct Places {
    pub(super) of: Vec<Loc>,
    pub(super) slots: u32,
    /// The registers to give back.
    pub(super) kept: Vec<Reg>,
    pub(super) kept_points: Vec<Xmm>,
    /// What a call saves that the program seldom gets to: such a call spoils nothing, so that
    /// it costs nothing elsewhere. In the order of the values.
    pub(super) saved: Vec<(Val, Vec<Loc>)>,
}

fn register(i: usize) -> Loc {
    match i {
        _ if i < SPOILED.len() => Loc::Reg(SPOILED[i]),
        _ if i < WHOLES => Loc::Reg(KEPT[i - SPOILED.len()]),
        _ => Loc::Point((i - WHOLES) as Xmm + FIRST_POINT),
    }
}

/// Values that share a place, by the first of them.
struct Groups {
    of: Vec<Val>,
}

impl Groups {
    fn find(&mut self, v: Val) -> Val {
        let mut last = v;
        while self.of[last as usize] != last {
            self.of[last as usize] = self.of[self.of[last as usize] as usize];
            last = self.of[last as usize];
        }
        last
    }
}

/// Lets a `Phi` and what it chooses from share a place, the innermost loops first.
fn join_choices(g: &Graph, shape: &Shape, lives: &mut Lives) -> Groups {
    let mut groups = Groups {
        of: (0..g.insts.len() as Val).collect(),
    };
    let mut choices: Vec<(u32, Val, Val)> = Vec::new();
    for b in &shape.order {
        for v in &g.blocks[*b as usize].insts {
            let Op::Phi(i) = g.op(*v) else {
                break;
            };
            let block = &g.blocks[*b as usize];
            for (a, from) in g.phis[i as usize].iter().zip(&block.preds) {
                if !g.op(*a).is_free() {
                    choices.push((g.blocks[*from as usize].depth, *v, *a));
                }
            }
        }
    }
    choices.sort_by_key(|(depth, ..)| std::cmp::Reverse(*depth));
    for (_, v, a) in choices {
        let (v, a) = (groups.find(v), groups.find(a));
        let same = shape.floats[v as usize] == shape.floats[a as usize];
        if v == a || !same || overlap(&lives.spans[v as usize], &lives.spans[a as usize]) {
            continue;
        }
        let count = |v: Val| lives.spans[v as usize].len();
        let (large, small) = if count(v) < count(a) { (a, v) } else { (v, a) };
        groups.of[small as usize] = large;
        let more = std::mem::take(&mut lives.spans[small as usize]);
        absorb(&mut lives.spans[large as usize], &more);
        lives.weight[large as usize] += lives.weight[small as usize];
    }
    groups
}

/// The registers where a value would save a move, for the group of each value.
fn wishes(g: &Graph, shape: &Shape, groups: &mut Groups) -> Vec<(Val, Wish)> {
    let mut all = Vec::new();
    for b in &shape.order {
        for v in &g.blocks[*b as usize].insts {
            match g.op(*v) {
                Op::Param(i) if (i as usize) < 4 && g.params <= 4 => {
                    all.push((groups.find(*v), Wish::Reg(i as usize)));
                }
                Op::Call(i) => {
                    let (target, args) = &g.calls[i as usize];
                    let words = args.len() - usize::from(target.has_value());
                    if words <= 4 && !matches!(target, Target::Runtime(_)) {
                        for (i, a) in args[..words].iter().enumerate() {
                            all.push((groups.find(*a), Wish::Reg(i)));
                        }
                    }
                }
                Op::Bin(_) | Op::Un(_) | Op::Select => {
                    let [a, b, _] = g.args(*v);
                    let own = groups.find(*v);
                    for a in [a, b] {
                        if a != NONE && !g.op(a).is_free() {
                            let a = groups.find(a);
                            all.push((own, Wish::Like(a)));
                            all.push((a, Wish::Like(own)));
                        }
                    }
                }
                Op::Phi(i) => {
                    let own = groups.find(*v);
                    for a in &g.phis[i as usize] {
                        let a = groups.find(*a);
                        if a != own && !g.op(a).is_free() {
                            all.push((own, Wish::Like(a)));
                            all.push((a, Wish::Like(own)));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    all.sort_by_key(|(v, _)| *v);
    all
}

#[derive(Clone, Copy)]
enum Wish {
    Reg(usize),
    Like(Val),
}

impl Target {
    /// Whether the last argument is the value of the function.
    pub(super) fn has_value(self) -> bool {
        matches!(self, Target::Lambda(_) | Target::Value)
    }
}

/// When a place is taken: the end of each span by its start. In a large function there are
/// many, and new ones come anywhere among them.
#[derive(Clone, Default)]
struct Taken(BTreeMap<u32, u32>);

impl Taken {
    fn add(&mut self, spans: &[Span]) {
        self.0.extend(spans.iter().copied());
    }

    fn is_free(&self, spans: &[Span]) -> bool {
        spans.iter().all(|(start, end)| {
            let last = self.0.range(..end).next_back();
            last.is_none_or(|(_, until)| until <= start)
        })
    }
}

pub(super) fn places(g: &Graph, shape: &Shape, mut lives: Lives) -> Places {
    let mut groups = join_choices(g, shape, &mut lives);
    let wishes = wishes(g, shape, &mut groups);
    let mut taken = vec![Taken::default(); WHOLES + POINTS];
    let spoiled = lives
        .calls
        .iter()
        .filter(|(.., is_cold)| !is_cold)
        .map(|(at, ..)| (at + SPOILS, at + SPOILS + 1))
        .collect();
    let is_kept = |i: usize| (SPOILED.len()..WHOLES).contains(&i) || i >= WHOLES + SPOILED_POINTS;
    for (i, spans) in taken.iter_mut().enumerate() {
        if !is_kept(i) {
            spans.0.clone_from(&spoiled);
        }
    }
    let mut order: Vec<(f32, Val)> = Vec::new();
    for v in 0..g.insts.len() as Val {
        let spans = &lives.spans[v as usize];
        if groups.of[v as usize] == v && !spans.is_empty() {
            let length: u32 = spans.iter().map(|(from, to)| to - from).sum();
            order.push((lives.weight[v as usize] / (length as f32 + 8.0), v));
        }
    }
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut of = vec![Loc::Nowhere; g.insts.len()];
    let mut chosen: Vec<u8> = vec![u8::MAX; g.insts.len()];
    let mut slots: Vec<Taken> = Vec::new();
    for (_, v) in order {
        let spans = &lives.spans[v as usize];
        let range = match shape.floats[v as usize] {
            true => WHOLES..WHOLES + POINTS,
            false => 0..WHOLES,
        };
        let is_free = |i: usize| range.contains(&i) && taken[i].is_free(spans);
        let from = wishes.partition_point(|(w, _)| *w < v);
        let own = wishes[from..].iter().take_while(|(w, _)| *w == v);
        let wished = own.filter_map(|(_, wish)| match wish {
            Wish::Reg(i) => Some(*i),
            Wish::Like(other) => {
                let i = chosen[groups.of[*other as usize] as usize];
                (i != u8::MAX).then_some(i as usize)
            }
        });
        // One that has to be saved first is only worth it for what is used more than that.
        let is_new = |i: usize| is_kept(i) && taken[i].0.is_empty();
        let is_worth_it = lives.weight[v as usize] > 2.0;
        let mut candidates = wished.chain(range.clone()).filter(|i| is_free(*i));
        let found = candidates.find(|i| !is_new(*i));
        let found = found.or_else(|| {
            let mut new = range.clone().filter(|i| is_free(*i));
            new.next().filter(|_| is_worth_it)
        });
        if let Some(i) = found {
            taken[i].add(spans);
            chosen[v as usize] = i as u8;
            of[v as usize] = register(i);
            continue;
        }
        let slot = slots.iter().position(|s| s.is_free(spans));
        let slot = slot.unwrap_or_else(|| {
            slots.push(Taken::default());
            slots.len() - 1
        });
        slots[slot].add(spans);
        of[v as usize] = Loc::Slot(slot as u32);
    }
    for v in 0..g.insts.len() as Val {
        of[v as usize] = of[groups.find(v) as usize];
    }
    let mut saved = Vec::new();
    for (at, v, _) in lives.calls.iter().filter(|(.., is_cold)| *is_cold) {
        let spoiled = (at + SPOILS, at + SPOILS + 1);
        let own = (0..WHOLES + POINTS)
            .filter(|i| !is_kept(*i) && !taken[*i].is_free(&[spoiled]))
            .map(register)
            .collect::<Vec<Loc>>();
        if !own.is_empty() {
            saved.push((*v, own));
        }
    }
    saved.sort_unstable_by_key(|(v, _)| *v);
    let kept = (0..WHOLES + POINTS).filter(|i| is_kept(*i) && !taken[*i].0.is_empty());
    let (mut whole, mut points) = (Vec::new(), Vec::new());
    for i in kept {
        match register(i) {
            Loc::Reg(r) => whole.push(r),
            Loc::Point(x) => points.push(x),
            _ => {}
        }
    }
    Places {
        kept: whole,
        kept_points: points,
        saved,
        of,
        slots: slots.len() as u32,
    }
}
