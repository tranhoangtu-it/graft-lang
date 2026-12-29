//! What is known about memory at a place of a function, so that it isn't read again.
//!
//! Two addresses can be the same unless something says that they are not: they are different
//! offsets from one value, or belong to different blocks of the frame, or one of them is in a
//! block of the frame whose address nobody else ever got.

use super::build::{Builder, Spot};
use super::fold::is_comparison;
use super::graph::{Op, Symbol, Val, NONE};
use crate::ir::{Bin, Cell};

/// What a function or a loop can write to.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub(super) enum Writes {
    #[default]
    Nothing,
    /// Everything but the lengths of lists.
    Values,
    Anything,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Word,
    /// The length of a list.
    Length,
    Byte,
}

/// A place in memory, and what it holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Seen {
    base: Val,
    offset: i32,
    kind: Kind,
    value: Val,
}

/// More are not remembered: looking for one takes time.
const MAX_SEEN: usize = 48;

#[derive(Clone, Default)]
pub(super) struct Memory {
    seen: Vec<Seen>,
}

impl Memory {
    /// What is known on this way and on the other one.
    pub(super) fn keep_common(&mut self, other: &Memory) {
        self.seen.retain(|s| other.seen.contains(s));
    }

    pub(super) fn forget_all(&mut self) {
        self.seen.clear();
    }

    fn note(&mut self, seen: Seen) {
        if self.seen.len() == MAX_SEEN {
            self.seen.remove(0);
        }
        self.seen.push(seen);
    }
}

/// A block of the frame.
#[derive(Default)]
pub(super) struct Block {
    /// Someone else may know its address.
    has_escaped: bool,
    /// The function whose value this is, for a lambda with what it uses from around it. Such a
    /// block is written once, before anyone reads it.
    lambda: Option<u32>,
    given: Vec<(i32, Val)>,
    /// The length of an array, which stays as it is unless a part of the array is lent.
    length: Option<Val>,
    is_lent: bool,
}

impl Builder<'_> {
    /// The block of the frame an address is in, if it is in one.
    fn block_of(&self, v: Val) -> Option<usize> {
        let [a, b, _] = self.g.args(v);
        match self.g.op(v) {
            Op::Frame(frame, _) => Some(frame as usize),
            Op::Scaled(_) => self.block_of(a),
            Op::Bin(Bin::Add) => self.block_of(a).or_else(|| self.block_of(b)),
            _ => None,
        }
    }

    /// The value goes where it can't be followed.
    pub(super) fn escapes(&mut self, v: Val) {
        if let Some(at) = self.block_of(v) {
            self.blocks[at].has_escaped = true;
        }
    }

    /// Takes note of what an operation does with addresses.
    pub(super) fn operands(&mut self, op: Op, args: [Val; 3]) {
        let keeps = match op {
            Op::Bin(op) => op == Bin::Add || is_comparison(op),
            Op::Scaled(_) => true,
            _ => false,
        };
        if !keeps && !self.blocks.is_empty() {
            args.iter()
                .filter(|a| **a != NONE)
                .for_each(|a| self.escapes(*a));
        }
    }

    /// The function a block of the frame is the value of.
    pub(super) fn lambda(&self, frame: u32) -> Option<u32> {
        self.blocks[frame as usize].lambda
    }

    /// Whether what is there can never change.
    fn is_fixed(&self, base: Val) -> bool {
        matches!(self.g.op(base), Op::Symbol(i) if self.g.symbols[i as usize].is_fixed())
    }

    /// A call or a loop that writes to memory: what others can't reach stays.
    pub(super) fn others_write(&mut self, writes: Writes) {
        self.retain(writes, |b, s| {
            b.block_of(s.base)
                .is_some_and(|at| !b.blocks[at].has_escaped)
        });
    }

    /// The same for a loop with its own stores.
    pub(super) fn round_writes(&mut self, writes: Writes) {
        self.retain(writes, |_, _| false);
    }

    fn retain(&mut self, writes: Writes, stays: impl Fn(&Self, &Seen) -> bool) {
        if writes == Writes::Nothing {
            return;
        }
        let mut seen = std::mem::take(&mut self.memory.seen);
        seen.retain(|s| {
            s.kind == Kind::Length && writes == Writes::Values
                || self.is_fixed(s.base)
                || stays(self, s)
        });
        self.memory.seen = seen;
    }

    /// Whether a store of `size` bytes can change what is known.
    fn touches(&self, s: &Seen, at: Spot, size: i32, is_poke: bool) -> bool {
        if s.kind == Kind::Length && !is_poke || self.is_fixed(s.base) {
            return false;
        }
        if s.base == at.base {
            let own = if s.kind == Kind::Byte { 1 } else { 8 };
            return s.offset < at.offset + size && at.offset < s.offset + own;
        }
        match (self.block_of(s.base), self.block_of(at.base)) {
            (Some(a), Some(b)) => a == b,
            (Some(a), None) | (None, Some(a)) => self.blocks[a].has_escaped,
            (None, None) => true,
        }
    }

    /// `at` has the offset of `op`.
    pub(super) fn store(&mut self, op: Op, at: Spot, v: Val) {
        self.escapes(v);
        let size = if matches!(op, Op::StoreByte(_)) { 1 } else { 8 };
        let is_poke = matches!(op, Op::Poke(_));
        if let Op::Frame(frame, 0) = self.g.op(at.base) {
            self.note_block(frame as usize, at.offset, v, is_poke);
        }
        let mut seen = std::mem::take(&mut self.memory.seen);
        seen.retain(|s| !self.touches(s, at, size, is_poke));
        self.memory.seen = seen;
        self.act(op, [at.base, v, at.guard]);
        if size == 8 {
            self.memory.note(Seen {
                base: at.base,
                offset: at.offset,
                kind: Kind::Word,
                value: v,
            });
        }
    }

    /// The first word of a lambda is its code, and that of an array its length.
    fn note_block(&mut self, frame: usize, offset: i32, v: Val, is_poke: bool) {
        let code = match self.g.op(v) {
            Op::Symbol(i) => match self.g.symbols[i as usize] {
                Symbol::Code(unit) => Some(unit),
                _ => None,
            },
            _ => None,
        };
        let block = &mut self.blocks[frame];
        if offset == 0 && code.is_some() {
            block.lambda = code;
            block.given.clear();
        }
        if block.lambda.is_some() {
            block.given.push((offset, v));
        }
        if is_poke && offset == 0 {
            block.is_lent |= block.length.is_some();
            block.length = (!block.is_lent).then_some(v);
        }
    }

    /// The word or byte at an address.
    pub(super) fn load(&mut self, op: Op, at: Spot) -> Val {
        let (kind, offset) = match op {
            Op::LoadByte(offset) => (Kind::Byte, offset),
            Op::Load(offset) => (Kind::Word, offset),
            _ => (Kind::Length, 0),
        };
        if let Some(v) = self.fixed_word(at.base, offset, kind) {
            return v;
        }
        let found = self.memory.seen.iter_mut().find(|s| {
            let same = (s.base, s.offset) == (at.base, offset);
            same && (s.kind == Kind::Byte) == (kind == Kind::Byte)
        });
        if let Some(s) = found {
            if kind == Kind::Length {
                s.kind = kind;
            }
            return s.value;
        }
        let value = self.act(op, [at.base, at.guard, NONE]);
        self.memory.note(Seen {
            base: at.base,
            offset,
            kind,
            value,
        });
        value
    }

    /// A word that is known without a look: those before the elements of a constant list or
    /// text, the length of an array, and what a lambda was given.
    fn fixed_word(&mut self, base: Val, offset: i32, kind: Kind) -> Option<Val> {
        match self.g.op(base) {
            Op::Symbol(i) if kind != Kind::Byte && (offset == 0 || offset == -8) => {
                let len = match &self.g.symbols[i as usize] {
                    Symbol::Text(t) => t.len() as i64,
                    Symbol::Data(Cell::List(len, _)) => *len,
                    _ => return None,
                };
                // One that lies in read-only memory has no room.
                Some(self.number(if offset == 0 { len } else { 0 }))
            }
            Op::Frame(frame, 0) => {
                let block = &self.blocks[frame as usize];
                if kind == Kind::Length && block.length.is_some() {
                    return block.length;
                }
                let given = block.given.iter().rev().find(|g| g.0 == offset);
                given.map(|g| g.1).filter(|_| kind == Kind::Word)
            }
            _ => None,
        }
    }

    pub(super) fn length(&mut self, list: Val) -> Val {
        let at = self.split(list);
        if at.offset != 0 {
            return self.load(Op::Load(at.offset), at);
        }
        self.load(Op::Len, at)
    }
}
