//! Whole numbers of which only their use says what kind they are.
//!
//! In `let mut crc = 0;` the `0` says nothing about a kind, and what it is shows when a `u32` is
//! combined with `crc` further down. So a number as it is written is a `Ty::Unkinded`, which goes
//! wherever a whole number can and becomes one of the kind that is called for where it first meets
//! one. What was only used as a position, or beside a length, is a length. If nothing says more, it
//! is an `i64`, and an `i32` as in Rust when it was read from a text.
//!
//! The library says the kinds of its numbers itself, so there a number as it is written has one,
//! unless the function reads something.

use crate::ast::{Kind, Node};
use crate::defs::{last_part, Signatures};
use crate::types::{Ty, Whole, LEN, U64};

use super::context::Cx;
use super::wide::made_by;
use super::Checker;

/// Whether the call makes a value of the type that its place calls for: of a text or of another
/// number, or by a function of the program that can do so for any type.
fn is_reading(n: &Node, sigs: &Signatures) -> bool {
    if n.kind != Kind::Call {
        return false;
    }
    let name = n.val.split("::<").next().unwrap_or(&n.val);
    matches!(name, ".parse" | ".try_into")
        || sigs.makes_any(last_part(name.trim_start_matches('.')))
}

/// Whether there is such a call in the function.
pub(super) fn has_reading(n: &Node, sigs: &Signatures) -> bool {
    is_reading(n, sigs) || n.kids.iter().any(|k| has_reading(k, sigs))
}

/// A number without a kind, and what its uses said about it so far.
#[derive(Clone, Copy)]
pub(super) struct Unkinded {
    /// Its number, as in `Ty::Unkinded`.
    at: u32,
    /// It was used as a position or a count, or beside one.
    is_position: bool,
    /// It is an end of a range as a value, which has no room for a number of 128 bits.
    ends_range: bool,
}

/// How many functions that call each other are looked through for what reads a value.
const MOST_CALLS: usize = 4;

impl Checker<'_> {
    /// Says of the numbers without a kind that functions of the program gave whether they were
    /// read, and gives them all a kind.
    pub(super) fn settle_kinds(&self, cx: &mut Cx<'_>) {
        for (ty, function) in std::mem::take(&mut cx.made) {
            if matches!(cx.resolve(ty), Ty::Unkinded(_)) && self.reads(&function, MOST_CALLS) {
                cx.read.push(ty);
            }
        }
        cx.settle_kinds();
    }

    /// Whether a function of the program makes a value of a type that its call decides of a text
    /// or of another number.
    fn reads(&self, function: &str, depth: usize) -> bool {
        let of = |n: &Node| {
            let name = n.val.split("::<").next().unwrap_or(&n.val);
            let last = last_part(name.trim_start_matches('.'));
            let is_own = depth > 0 && self.sigs.makes_any(last);
            matches!(last, "parse" | "try_into" | "from_str" | "try_from")
                || is_own
                    && self
                        .project
                        .items
                        .iter()
                        .any(|f| last_part(&f.val) == last && self.reads(&f.val, depth - 1))
        };
        fn any(n: &Node, of: &dyn Fn(&Node) -> bool) -> bool {
            n.kind == Kind::Call && of(n) || n.kids.iter().any(|k| any(k, of))
        }
        let mut items = self.project.items.iter();
        items.any(|f| f.kind == Kind::Fn && f.val == function && any(f, &of))
    }
}

impl Cx<'_> {
    /// The type of a whole number as it is written, where a `want` is called for.
    pub(super) fn written_number(&mut self, want: Option<Ty>) -> Ty {
        match want {
            Some(ty @ Ty::Unkinded(_)) => ty,
            None | Some(Ty::Infer(_)) if self.has_kinds => self.fresh_unkinded(),
            _ => Ty::I64,
        }
    }

    /// The type of what is matched, where nothing but a pattern says that it is a whole number.
    pub(super) fn matched_as<'n>(
        &mut self,
        ty: Ty,
        mut patterns: impl Iterator<Item = &'n Node>,
    ) -> Ty {
        fn is_number(p: &Node) -> bool {
            match p.kind {
                Kind::Int => true,
                Kind::Unary | Kind::RangePattern | Kind::OneOf => p.kids.iter().any(is_number),
                _ => false,
            }
        }
        if !self.has_kinds || !matches!(ty, Ty::Infer(_)) || !patterns.any(is_number) {
            return ty;
        }
        let number = self.fresh_unkinded();
        self.unify(ty, number);
        number
    }

    pub(super) fn fresh_unkinded(&mut self) -> Ty {
        let at = self.infer.len() as u32;
        self.infer.push(None);
        self.unkinded.push(Unkinded {
            at,
            is_position: false,
            ends_range: false,
        });
        Ty::Unkinded(at)
    }

    /// What is known about the number `at`. They were met in the order of their numbers.
    fn about(&mut self, at: u32) -> Option<&mut Unkinded> {
        let found = self.unkinded.binary_search_by_key(&at, |u| u.at).ok()?;
        self.unkinded.get_mut(found)
    }

    /// Says what kind a number is of that has none yet, if `a` or `b` is one and the other can be
    /// its type. `None` when it is for others to say whether they go together.
    pub(super) fn say_unkinded(&mut self, a: Ty, b: Ty) -> Option<bool> {
        let (at, other) = match (a, b) {
            (Ty::Unkinded(i), t) | (t, Ty::Unkinded(i)) => (i, t),
            _ => return None,
        };
        if matches!(other, Ty::Infer(_)) {
            return None;
        }
        if other == LEN {
            // Beside a length it is one, which may yet meet a kind that a program wrote.
            self.note_position(at);
            return Some(true);
        }
        let known = self.about(at).copied();
        if let (Ty::Unkinded(other), Some(known)) = (other, known) {
            // They are one from here on.
            if let Some(both) = self.about(other) {
                both.is_position |= known.is_position;
                both.ends_range |= known.ends_range;
            }
        }
        let has_room = known.is_none_or(|u| !u.ends_range && !u.is_position);
        let fits = other.is_whole() || other.is_wide() && has_room;
        if fits {
            self.infer[at as usize] = Some(other);
        }
        Some(fits)
    }

    /// What a position or a count is called for as. It is a `usize` in Rust, which is said here
    /// of a number that has no other kind.
    pub(super) fn position(&mut self) -> Ty {
        if !self.has_kinds {
            return Ty::I64;
        }
        let ty = self.fresh_unkinded();
        self.counts(ty);
        ty
    }

    fn note_position(&mut self, at: u32) {
        if let Some(number) = self.about(at) {
            number.is_position = true;
        }
    }

    /// Notes that a number is an end of a range as a value.
    pub(super) fn ends_a_range(&mut self, at: u32) {
        if let Some(number) = self.about(at) {
            number.ends_range = true;
        }
    }

    /// Notes that a number is used as a position or a count, for one that has no kind yet.
    pub(super) fn counts(&mut self, ty: Ty) {
        if let Ty::Unkinded(at) = self.resolve(ty) {
            self.note_position(at);
        }
    }

    /// Whether it is a number without a kind that was used as a position.
    pub(super) fn is_position(&mut self, ty: Ty) -> bool {
        match self.resolve(ty) {
            Ty::Unkinded(at) => self.about(at).is_some_and(|u| u.is_position),
            _ => false,
        }
    }

    /// The type that a function of the library, called by `n`, wants its argument `at` to be. Where
    /// the library takes an `i64`, Rust says more: `x.min(y)` takes another one of the kind of `x`,
    /// `u8::max(a, b)` two of the kind it is written with, `x.pow(y)` a `u32`, and the rest are
    /// counts and positions.
    pub(super) fn asked_by_library(&mut self, n: &Node, at: usize, param: Ty) -> Ty {
        if !self.has_kinds {
            return param;
        }
        if at == 0 && matches!(self.resolve(param), Ty::I64 | Ty::Infer(_)) {
            // `u8::try_from(n)` takes any of them.
            let written = n.val.split_once("::").filter(|(_, f)| !f.contains("from"));
            let owner = written.and_then(|(owner, _)| made_by(owner));
            if let Some(kind) = owner.filter(|t| t.is_whole()) {
                self.unify(param, kind);
                return kind;
            }
        }
        if param != Ty::I64 {
            return param;
        }
        let counts = |name: &str| {
            let name = name.rsplit("::").next().unwrap_or(name);
            ["pow", "shl", "shr", "rotate_"]
                .iter()
                .any(|c| name.contains(c))
        };
        let first = n.kids[0].ty.get().map(|t| self.resolve(t.target()));
        match first.filter(|_| at > 0) {
            // An exponent, and by how many bits something is moved.
            Some(t) if (t.is_whole() || t.is_wide()) && counts(&n.val) => Ty::Int(Whole::U32),
            Some(t) if t.has_point() && counts(&n.val) => Ty::Int(Whole::I32),
            Some(t) if t.is_whole() => t,
            _ => self.position(),
        }
    }

    /// Gives a kind to every number that has none at the end of the function.
    pub(super) fn settle_kinds(&mut self) {
        let read: Vec<Ty> = std::mem::take(&mut self.read)
            .into_iter()
            .map(|ty| self.resolve(ty))
            .collect();
        for u in std::mem::take(&mut self.unkinded) {
            let kind = match (read.contains(&Ty::Unkinded(u.at)), u.is_position) {
                (true, true) => U64,
                (true, false) => Ty::Int(Whole::I32),
                (false, true) => LEN,
                (false, false) => Ty::I64,
            };
            self.infer[u.at as usize].get_or_insert(kind);
        }
    }
}
