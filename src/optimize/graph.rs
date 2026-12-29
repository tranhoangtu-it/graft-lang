//! What a function is while it is made fast: blocks of instructions, each of which gives at
//! most one value. A value never changes; where ways through the function meet that disagree
//! about a variable, a `Phi` at the start of the block chooses.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::asm::Rt;
use crate::ir::{Bin, Cell, Un};
use crate::link::{Os, STATIC_SLOT};

/// The numbers and small keys here come from the compiler itself, so a quick hash will do.
#[derive(Default)]
pub(super) struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u64(u64::from(*b)));
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_u64(&mut self, n: u64) {
        let mixed = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517C_C1B7_2722_0A95);
        self.0 = mixed ^ (mixed >> 32);
    }

    fn write_i64(&mut self, n: i64) {
        self.write_u64(n as u64);
    }

    fn write_isize(&mut self, n: isize) {
        self.write_u64(n as u64);
    }
}

pub(super) type QuickMap<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;

/// An instruction, and the value it gives.
pub(super) type Val = u32;
pub(super) type Blk = u32;
/// No value, where one can be missing.
pub(super) const NONE: Val = u32::MAX;

/// Something that has an address the linker knows. Units are numbered as in `units.rs`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) enum Symbol {
    Text(String),
    Data(Cell),
    /// A table that belongs to no single function.
    Table(String),
    /// The record that says which function something was written in.
    Site(u32),
    /// The code of a unit.
    Code(u32),
    /// The word that holds the address of the code of a unit.
    Value(u32),
    /// The words the runtime keeps its state in.
    Heap,
}

impl Symbol {
    /// Whether what is there stays the same while the program runs.
    pub(super) fn is_fixed(&self) -> bool {
        match self {
            Symbol::Heap => false,
            Symbol::Table(name) => !name.starts_with(STATIC_SLOT),
            _ => true,
        }
    }
}

/// What a call goes to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Target {
    Unit(u32),
    /// The same for a lambda, whose value is the last argument.
    Lambda(u32),
    Runtime(Rt),
    /// A routine that comes with the executable, by its name.
    Routine(&'static str),
    /// The function whose value is the last argument.
    Value,
}

/// Why a check stops the program: the line and the record that a message mentions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Fault {
    pub(super) line: Val,
    pub(super) site: Val,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Op {
    /// A value nobody looks at.
    Undef,
    Const(i64),
    /// The address of `symbols[i]`.
    Symbol(u32),
    /// The address of a byte of a block of the frame.
    Frame(u32, i32),
    /// Word `i` of what the function is given.
    Param(u32),
    /// The value of the lambda this is, by which it finds what it uses from around it.
    Env,
    /// The address of the words the runtime keeps the state of this thread in.
    State(Os),
    Bin(Bin),
    Un(Un),
    /// `a + b * scale`, with a scale the processor has.
    Scaled(u8),
    /// By a number that is not 0, after the check `c`.
    Div {
        remainder: bool,
        signed: bool,
        /// Neither of the two is negative.
        is_small: bool,
    },
    /// `if a { b } else { c }`
    Select,
    /// The word at `a` plus an offset. `b` is the check that has to come first, if any.
    Load(i32),
    /// The length of the list at `a`, which only `Poke` and calls can change.
    Len,
    LoadByte(i32),
    /// Stores `b` at `a` plus an offset, after the check `c`.
    Store(i32),
    /// The same for a word that may be the length of a list.
    Poke(i32),
    StoreByte(i32),
    /// Stores `b` in `count` words, `step` bytes apart, from `a` on.
    Fill {
        count: u32,
        step: i32,
    },
    /// What other threads see as one step, on the word at `a`: with `b`, and with `c` for the
    /// new word of a `Cas`. Nothing that is read from memory is moved to its other side.
    Atomic(Rt),
    /// Stops the program unless `a < b`, both without a sign.
    InRange(u32),
    /// Stops the program if `a` is 0.
    NotZero(u32),
    /// Calls `calls[i]`.
    Call(u32),
    /// One of `phis[i]`, by the way that was taken into the block.
    Phi(u32),
}

impl Op {
    /// Whether two of them with the same operands give the same, whenever they are worked out,
    /// and nobody can see how often that is done.
    pub(super) fn is_pure(self) -> bool {
        matches!(
            self,
            Op::Undef
                | Op::Const(_)
                | Op::Symbol(_)
                | Op::Frame(..)
                | Op::Param(_)
                | Op::Env
                | Op::State(_)
                | Op::Bin(_)
                | Op::Un(_)
                | Op::Scaled(_)
                | Op::Div { .. }
                | Op::Select
        )
    }

    pub(super) fn is_check(self) -> bool {
        matches!(self, Op::InRange(_) | Op::NotZero(_))
    }

    /// Whether it writes to memory or lets others do that.
    pub(super) fn writes(self) -> bool {
        matches!(
            self,
            Op::Store(_)
                | Op::Poke(_)
                | Op::StoreByte(_)
                | Op::Fill { .. }
                | Op::Call(_)
                | Op::Atomic(_)
        )
    }

    /// Whether it has to stay when nobody wants its value.
    pub(super) fn acts(self) -> bool {
        self.writes() || self.is_check()
    }

    /// Whether it is a constant or an address that takes one instruction at most, so that
    /// it is worked out again wherever it is needed.
    pub(super) fn is_free(self) -> bool {
        matches!(
            self,
            Op::Undef | Op::Const(_) | Op::Symbol(_) | Op::Frame(..)
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Inst {
    pub(super) op: Op,
    pub(super) args: [Val; 3],
    pub(super) block: Blk,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum End {
    Jump(Blk),
    Branch {
        cond: Val,
        yes: Blk,
        no: Blk,
    },
    /// `NONE` for nothing.
    Return(Val),
    /// Nothing gets here: a call before it never comes back.
    Never,
}

#[derive(Clone, Debug)]
pub(super) struct Block {
    pub(super) insts: Vec<Val>,
    pub(super) end: End,
    /// The blocks that lead here, in the order of the operands of a `Phi`.
    pub(super) preds: Vec<Blk>,
    /// How many loops are around it.
    pub(super) depth: u32,
}

/// A loop: the block before it, which leads only to its first block.
#[derive(Clone, Copy, Debug)]
pub(super) struct Loop {
    pub(super) before: Blk,
    pub(super) first: Blk,
}

#[derive(Debug, Default)]
pub(super) struct Graph {
    pub(super) insts: Vec<Inst>,
    pub(super) blocks: Vec<Block>,
    pub(super) symbols: Vec<Symbol>,
    symbol_at: HashMap<Symbol, u32>,
    pub(super) calls: Vec<(Target, Vec<Val>)>,
    pub(super) phis: Vec<Vec<Val>>,
    pub(super) faults: Vec<Fault>,
    /// Words of each block of the frame.
    pub(super) frames: Vec<u32>,
    /// Inner ones before those around them.
    pub(super) loops: Vec<Loop>,
    /// How many words the function is given.
    pub(super) params: usize,
    /// What a value turned out to be the same as.
    same: Vec<Val>,
    /// Whether there are any of those.
    is_unsettled: bool,
    /// Constants and addresses, which are in no block: each is worked out where it is used.
    free: QuickMap<Op, Val>,
}

impl Graph {
    pub(super) fn block(&mut self, depth: u32) -> Blk {
        self.blocks.push(Block {
            insts: Vec::new(),
            end: End::Never,
            preds: Vec::new(),
            depth,
        });
        (self.blocks.len() - 1) as Blk
    }

    /// An instruction that is in no block yet.
    pub(super) fn inst(&mut self, op: Op, args: [Val; 3], block: Blk) -> Val {
        self.insts.push(Inst { op, args, block });
        self.same.push(NONE);
        (self.insts.len() - 1) as Val
    }

    /// A constant or an address, see [`Op::is_free`].
    pub(super) fn free(&mut self, op: Op) -> Val {
        if let Some(v) = self.free.get(&op) {
            return *v;
        }
        let v = self.inst(op, [NONE; 3], 0);
        self.free.insert(op, v);
        v
    }

    pub(super) fn number(&mut self, c: i64) -> Val {
        self.free(Op::Const(c))
    }

    pub(super) fn symbol(&mut self, symbol: Symbol) -> Val {
        let next = self.symbols.len() as u32;
        let at = *self.symbol_at.entry(symbol.clone()).or_insert(next);
        if at == next {
            self.symbols.push(symbol);
        }
        self.free(Op::Symbol(at))
    }

    pub(super) fn op(&self, v: Val) -> Op {
        self.insts[v as usize].op
    }

    pub(super) fn args(&self, v: Val) -> [Val; 3] {
        self.insts[v as usize].args
    }

    pub(super) fn constant(&self, v: Val) -> Option<i64> {
        match self.insts.get(v as usize)?.op {
            Op::Const(c) => Some(c),
            _ => None,
        }
    }

    pub(super) fn jump(&mut self, from: Blk, to: Blk) {
        self.blocks[from as usize].end = End::Jump(to);
        self.blocks[to as usize].preds.push(from);
    }

    pub(super) fn branch(&mut self, from: Blk, cond: Val, yes: Blk, no: Blk) {
        self.blocks[from as usize].end = End::Branch { cond, yes, no };
        self.blocks[yes as usize].preds.push(from);
        self.blocks[no as usize].preds.push(from);
    }

    /// From now on `v` stands for `other`.
    pub(super) fn replace(&mut self, v: Val, other: Val) {
        let other = self.find(other);
        if other != v {
            self.same[v as usize] = other;
            self.is_unsettled = true;
        }
    }

    pub(super) fn is_replaced(&self, v: Val) -> bool {
        self.same[v as usize] != NONE
    }

    /// The value that `v` stands for.
    pub(super) fn find(&mut self, v: Val) -> Val {
        if v == NONE {
            return v;
        }
        let mut last = v;
        while self.same[last as usize] != NONE {
            last = self.same[last as usize];
        }
        let mut at = v;
        while at != last {
            at = std::mem::replace(&mut self.same[at as usize], last);
        }
        last
    }

    /// Calls `f` for everything the instruction reads while the program runs well.
    pub(super) fn reads(&self, v: Val, f: &mut impl FnMut(Val)) {
        let inst = &self.insts[v as usize];
        let read: &[Val] = match inst.op {
            Op::Call(i) => &self.calls[i as usize].1,
            Op::Phi(i) => &self.phis[i as usize],
            // The check that comes first is no operand.
            Op::Load(_) | Op::LoadByte(_) => &inst.args[..1],
            Op::Store(_) | Op::Poke(_) | Op::StoreByte(_) | Op::Div { .. } => &inst.args[..2],
            _ => &inst.args,
        };
        read.iter().filter(|a| **a != NONE).for_each(|a| f(*a));
    }

    /// What a message mentions when the check `v` fails.
    pub(super) fn fault(&self, v: Val) -> Option<Fault> {
        match self.op(v) {
            Op::InRange(i) | Op::NotZero(i) => Some(self.faults[i as usize]),
            _ => None,
        }
    }

    /// The value a block ends with.
    pub(super) fn end_reads(&self, b: Blk) -> Val {
        match self.blocks[b as usize].end {
            End::Branch { cond, .. } => cond,
            End::Return(v) => v,
            _ => NONE,
        }
    }

    /// Whether anything leads to the block.
    pub(super) fn is_reached(&self, b: Blk) -> bool {
        b == 0 || !self.blocks[b as usize].preds.is_empty()
    }

    pub(super) fn successors(&self, b: Blk) -> impl Iterator<Item = Blk> {
        let (one, other) = match self.blocks[b as usize].end {
            End::Jump(to) => (Some(to), None),
            End::Branch { yes, no, .. } => (Some(yes), Some(no)),
            _ => (None, None),
        };
        one.into_iter().chain(other)
    }

    /// Writes what each operand turned out to be the same as in its place, and forgets the
    /// instructions that were replaced.
    pub(super) fn settle(&mut self) {
        if !std::mem::take(&mut self.is_unsettled) {
            return;
        }
        let mut same = std::mem::take(&mut self.same);
        let mut find = |v: &mut Val| {
            if *v != NONE && same[*v as usize] != NONE {
                let mut last = *v;
                while same[last as usize] != NONE {
                    last = same[last as usize];
                }
                // The next one that asks has a shorter way.
                let mut at = *v;
                while at != last {
                    at = std::mem::replace(&mut same[at as usize], last);
                }
                *v = last;
            }
        };
        for inst in &mut self.insts {
            inst.args.iter_mut().for_each(&mut find);
        }
        let lists = self.calls.iter_mut().map(|(_, args)| args);
        for list in lists.chain(&mut self.phis) {
            list.iter_mut().for_each(&mut find);
        }
        for fault in &mut self.faults {
            find(&mut fault.line);
            find(&mut fault.site);
        }
        for block in &mut self.blocks {
            match &mut block.end {
                End::Branch { cond: v, .. } | End::Return(v) => find(v),
                _ => {}
            }
        }
        for block in &mut self.blocks {
            block.insts.retain(|v| same[*v as usize] == NONE);
        }
        same.fill(NONE);
        self.same = same;
    }

    /// The blocks that can be reached, each after those it can only be reached through.
    pub(super) fn order(&self) -> Vec<Blk> {
        let mut state = vec![false; self.blocks.len()];
        let mut done = Vec::with_capacity(self.blocks.len());
        let mut path: Vec<(Blk, [Option<Blk>; 2])> = Vec::new();
        let next = |b: Blk| {
            let mut all = self.successors(b);
            [all.next(), all.next()]
        };
        state[0] = true;
        path.push((0, next(0)));
        while let Some((b, left)) = path.last_mut() {
            // The second way first, so that the first one follows the block at once.
            match left[1].take().or_else(|| left[0].take()) {
                Some(to) if !state[to as usize] => {
                    state[to as usize] = true;
                    path.push((to, next(to)));
                }
                Some(_) => {}
                None => {
                    done.push(*b);
                    path.pop();
                }
            }
        }
        done.reverse();
        done
    }

    /// Takes out what nobody reads and nobody can see.
    pub(super) fn sweep(&mut self) {
        let mut wanted = vec![false; self.insts.len()];
        let mut pending: Vec<Val> = Vec::new();
        let order = self.order();
        for b in &order {
            let block = &self.blocks[*b as usize];
            pending.extend(block.insts.iter().filter(|v| self.op(**v).acts()));
            pending.push(self.end_reads(*b));
        }
        while let Some(v) = pending.pop() {
            if v == NONE || std::mem::replace(&mut wanted[v as usize], true) {
                continue;
            }
            self.reads(v, &mut |a| pending.push(a));
            if let Some(f) = self.fault(v) {
                pending.extend([f.line, f.site]);
            }
        }
        for b in order {
            self.blocks[b as usize]
                .insts
                .retain(|v| wanted[*v as usize]);
        }
    }
}
