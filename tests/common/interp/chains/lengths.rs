//! Where Rust knows how many values a chain has, and what it does not ask for because of that.
//! `zip` and `take` go by position through lists, and by the number of values where a chain is
//! folded to its end. The rules are measured, by the programs of `chain_table.rs`; Rust does not
//! promise them.

use std::collections::VecDeque;

use super::{Chain, Machine, Source};

impl Machine<'_> {
    /// Whether Rust can reach the values by their positions, which `zip` does where both sides
    /// allow it (`TrustedRandomAccess`). Of a range nothing says here whether it was written
    /// with `..=`, for which that does not hold, and of a list not whether it is given away, for
    /// which it holds only in part.
    fn is_by_position(&self, from: &Source) -> bool {
        match &*from.0.borrow() {
            Chain::Items(_) | Chain::Numbers(_, 1, Some(_)) => true,
            Chain::Map(of, _) | Chain::Enumerate(of, _) | Chain::Skip(of, _) => {
                self.is_by_position(of)
            }
            Chain::Zip(.., is_by_position) => *is_by_position,
            _ => false,
        }
    }

    /// `a.zip(b)`. Where it goes by position, so does what is in its sides, and a `zip` in there
    /// has no partners to look for any more.
    pub(super) fn zipped(&self, a: Source, b: Source) -> Chain {
        let is_by_position = self.is_by_position(&a) && self.is_by_position(&b);
        if is_by_position {
            self.shorten(&a, 0);
            self.shorten(&b, 0);
        }
        Chain::Zip(a, b, is_by_position)
    }

    /// Leaves out the last `count` values, for which no function is called.
    fn shorten(&self, from: &Source, count: usize) {
        match &mut *from.0.borrow_mut() {
            Chain::Items(v) => v.truncate(v.len() - count),
            Chain::Numbers(_, _, Some(left)) => *left -= count as i64,
            Chain::Map(of, _) | Chain::Enumerate(of, _) => self.shorten(of, count),
            // Nothing is left of one that skips more than there is.
            Chain::Skip(of, skipped) if self.size(of) <= *skipped => {}
            Chain::Skip(of, _) => self.shorten(of, count),
            Chain::Zip(a, b, _) => {
                let (first, second) = (self.size(a), self.size(b));
                let left = first.min(second) - count;
                self.shorten(a, first - left);
                self.shorten(b, second - left);
            }
            other => panic!("interpreter: {other:?} by position"),
        }
    }

    /// How many values are left where Rust relies on it (`TrustedLen`); `usize::MAX` stands for
    /// no end.
    pub(super) fn trusted_len(&self, from: &Source) -> Option<usize> {
        let of = |from: &Source| self.trusted_len(from);
        let side = |side: &Option<Source>| side.as_ref().map_or(Some(0), of);
        Some(match &*from.0.borrow() {
            Chain::Items(v) => v.len(),
            Chain::Numbers(_, _, left) => left.map_or(usize::MAX, |n| n as usize),
            Chain::Repeat(_) | Chain::RepeatWith(_) => usize::MAX,
            Chain::Through(a) | Chain::Map(a, _) | Chain::Enumerate(a, _) | Chain::Rev(a) => of(a)?,
            Chain::Take(a, count) => of(a)?.min(*count),
            Chain::Skip(a, _) | Chain::StepBy(a, ..) if self.is_by_position(a) => {
                self.known_size(from)?
            }
            Chain::Zip(a, b, _) => of(a)?.min(of(b)?),
            Chain::Both(a, b) => side(a)?.saturating_add(side(b)?),
            Chain::Peekable(_, Some(None)) => 0,
            Chain::Peekable(a, seen) => of(a)?.saturating_add(usize::from(seen.is_some())),
            _ => return None,
        })
    }

    /// Prepares a chain for a question that goes to its end by `fold`. There `zip` looks how
    /// many pairs there are and asks for no value after them, and so does `take` by position.
    pub(super) fn folded(&self, from: &Source) {
        let mut chain = from.0.borrow_mut();
        let ends_at = match &*chain {
            Chain::Map(of, _)
            | Chain::Inspect(of, _)
            | Chain::Filter(of, _)
            | Chain::FilterMap(of, _)
            | Chain::Flat(of, ..)
            | Chain::Enumerate(of, _)
            | Chain::SkipWhile(of, ..)
            | Chain::Peekable(of, _) => return self.folded(of),
            Chain::Skip(of, count) if self.trusted_len(of).is_some_and(|n| *count <= n) => {
                return self.folded(of);
            }
            Chain::Both(a, b) => {
                return [a, b]
                    .into_iter()
                    .flatten()
                    .for_each(|side| self.folded(side));
            }
            Chain::Take(of, count) if self.is_by_position(of) => self.size(of).min(*count),
            Chain::Zip(a, b, _) => match (self.trusted_len(a), self.trusted_len(b)) {
                (Some(a), Some(b)) => a.min(b),
                _ => return,
            },
            _ => return,
        };
        let whole = std::mem::replace(&mut *chain, Chain::Items(VecDeque::new()));
        *chain = Chain::Take(Source::new(whole), ends_at);
    }

    /// The same for `count`, of which `take` has one of its own that asks for the values.
    pub(super) fn folded_to_count(&self, from: &Source) {
        match &*from.0.borrow() {
            Chain::Take(..) => return,
            Chain::Enumerate(of, _) | Chain::Peekable(of, _) => return self.folded_to_count(of),
            Chain::Skip(of, count) if self.trusted_len(of).is_some_and(|n| *count <= n) => {
                return self.folded_to_count(of);
            }
            Chain::Both(a, b) => {
                let sides = [a, b].into_iter().flatten();
                return sides.for_each(|side| self.folded_to_count(side));
            }
            _ => {}
        }
        self.folded(from);
    }

    /// How many values are left. Rust knows it for these without asking for one, and for no other.
    pub(super) fn known_size(&self, from: &Source) -> Option<usize> {
        let of = |from: &Source| self.known_size(from);
        Some(match &*from.0.borrow() {
            Chain::Items(v) => v.len(),
            Chain::Numbers(_, _, left) => (*left)? as usize,
            Chain::Through(a)
            | Chain::Map(a, _)
            | Chain::Inspect(a, _)
            | Chain::Enumerate(a, _)
            | Chain::Rev(a) => of(a)?,
            Chain::Take(a, count) => of(a)?.min(*count),
            Chain::Skip(a, count) => of(a)?.saturating_sub(*count),
            Chain::StepBy(a, step, true) => of(a)?.div_ceil(*step),
            Chain::StepBy(a, step, false) => of(a)? / *step,
            Chain::Zip(a, b, _) => of(a)?.min(of(b)?),
            Chain::Peekable(_, Some(None)) => 0,
            Chain::Peekable(a, seen) => of(a)? + usize::from(seen.is_some()),
            _ => return None,
        })
    }

    pub(super) fn size(&self, from: &Source) -> usize {
        self.known_size(from)
            .unwrap_or_else(|| panic!("interpreter: nobody knows the length of {from:?}"))
    }
}
