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
use crate::types::{Ty, LEN, RANGE, U64};

use super::context::Cx;
use super::rust_kinds::{self, Takes};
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
    /// All its bits were turned, `!n`, so that the upper ones are no longer those of a length.
    is_turned: bool,
}

impl Checker<'_> {
    /// Says of the numbers without a kind that functions of the program gave whether they were
    /// read, and gives them all a kind.
    pub(super) fn settle_kinds(&self, cx: &mut Cx<'_>) {
        for (ty, function) in std::mem::take(&mut cx.made) {
            if matches!(cx.resolve(ty), Ty::Unkinded(_)) && self.reads(&function, &mut Vec::new()) {
                cx.read.push(ty);
            }
        }
        cx.settle_kinds();
    }

    /// Whether a function of the program makes a value of a type that its call decides of a text
    /// or of another number, or calls one that does. `seen` are those that were looked at before.
    fn reads<'n>(&'n self, function: &str, seen: &mut Vec<&'n str>) -> bool {
        let mut items = self.project.items.iter();
        let found = items.find(|f| f.kind == Kind::Fn && f.val == function);
        match found {
            Some(f) if !seen.contains(&f.val.as_str()) => {
                seen.push(&f.val);
                self.reads_in(f, seen)
            }
            _ => false,
        }
    }

    fn reads_in<'n>(&'n self, n: &'n Node, seen: &mut Vec<&'n str>) -> bool {
        if n.kind == Kind::Call {
            let name = n.val.split("::<").next().unwrap_or(&n.val);
            let last = last_part(name.trim_start_matches('.'));
            if matches!(last, "parse" | "try_into" | "from_str" | "try_from") {
                return true;
            }
            let has_name = |f: &&Node| last_part(&f.val) == last;
            let mut called = self.project.items.iter().filter(has_name);
            if self.sigs.makes_any(last) && called.any(|f| self.reads(&f.val, seen)) {
                return true;
            }
        }
        n.kids.iter().any(|k| self.reads_in(k, seen))
    }
}
impl Cx<'_> {
    /// The type of a whole number as it is written, where a `want` is called for.
    pub(super) fn written_number(&mut self, want: Option<Ty>) -> Ty {
        match want {
            Some(ty @ Ty::Unkinded(_)) => ty,
            None | Some(Ty::Infer(_) | Ty::Dyn(..)) if self.has_kinds => self.fresh_unkinded(),
            _ => Ty::I64,
        }
    }

    /// The type of what is matched, where nothing but a pattern says that it is a whole number,
    /// and of what kind: `Ok(0..=100u8)`.
    pub(super) fn matched_as<'n>(
        &mut self,
        ty: Ty,
        patterns: impl Iterator<Item = &'n Node>,
    ) -> Ty {
        fn number(p: &Node) -> Option<&Node> {
            match p.kind {
                Kind::Int => Some(p),
                // The one with a kind, if there is one.
                Kind::Unary | Kind::RangePattern | Kind::OneOf => {
                    let mut all = p.kids.iter().filter_map(number);
                    let first = all.next()?;
                    Some(all.find(|n| kind(n).is_some()).unwrap_or(first))
                }
                _ => None,
            }
        }
        fn kind(n: &Node) -> Option<Ty> {
            match crate::ast::kind_of_literal(&n.val)? {
                "usize" => Some(U64),
                "isize" => Some(Ty::I64),
                name => made_by(name),
            }
        }
        if !self.has_kinds || !matches!(ty, Ty::Infer(_) | Ty::Unkinded(_)) {
            return ty;
        }
        let numbers: Vec<&Node> = patterns.filter_map(number).collect();
        let known = numbers.iter().find_map(|n| kind(n));
        let number = match known {
            Some(kind) => kind,
            None if numbers.is_empty() || ty != self.resolve(ty) => return ty,
            None if matches!(ty, Ty::Unkinded(_)) => return ty,
            None => self.fresh_unkinded(),
        };
        self.unify(ty, number);
        self.resolve(ty)
    }

    pub(super) fn fresh_unkinded(&mut self) -> Ty {
        let at = self.infer.len() as u32;
        self.infer.push(None);
        self.unkinded.push(Unkinded {
            at,
            is_position: false,
            ends_range: false,
            is_turned: false,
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
                both.is_turned |= known.is_turned;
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

    /// Notes that all bits of a number were turned, for one that may turn out to be a length.
    pub(super) fn turns_bits(&mut self, ty: Ty) {
        if let Ty::Unkinded(at) = self.resolve(ty) {
            if let Some(number) = self.about(at) {
                number.is_turned = true;
            }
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

    /// Notes that a value of type `got` goes where the program wrote `want`: a result, a parameter,
    /// a field or the type of a `let`. After `let mut h = 0; for b in s.bytes() { h = (h << 5) + b }`
    /// `h` is a `u8`, and where it is returned as an `i64` the program is none of Rust.
    pub(super) fn goes_where_written(&mut self, want: Ty, got: Ty) {
        let (want, got) = (self.resolve(want), self.resolve(got));
        let has_kind = |t: Ty| t.is_whole() && t != LEN && !matches!(t, Ty::Unkinded(_));
        // An `i64` can be one only because the library has no other kind to give.
        self.mixes |= want != got && has_kind(want) && has_kind(got) && got != Ty::I64;
    }

    /// The type that a function of the library, called by `n`, wants its argument `at` to be. Where
    /// the library takes an `i64`, Rust says more, see `rust_kinds.rs`.
    pub(super) fn asked_by_library(&mut self, n: &Node, at: usize, param: Ty) -> Ty {
        if !self.has_kinds {
            return param;
        }
        if at == 0 && matches!(self.resolve(param), Ty::I64 | Ty::Infer(_)) {
            // `char::from(n)`
            if n.val == "to_char::<u8>" {
                return rust_kinds::U8;
            }
            // `u8::max(a, b)`. `u8::try_from(n)` takes any of them.
            let written = n.val.split_once("::").filter(|(_, f)| !f.contains("from"));
            let owner = written.and_then(|(owner, _)| made_by(owner));
            if let Some(kind) = owner.filter(|t| t.is_whole()) {
                self.unify(param, kind);
                return kind;
            }
        }
        if param == RANGE {
            // One before a dot is of any kind, and any other one says which part is meant.
            let is_part = !n.val.starts_with('.') || at > 0;
            let kind = is_part.then(|| self.position());
            return Ty::range_of(kind.unwrap_or_else(|| self.fresh_unkinded()));
        }
        let (Ty::I64, Some(Ty::Named(full, _))) = (param, n.target.get()) else {
            return param;
        };
        match rust_kinds::taken(full, at) {
            Takes::Kind(kind) => kind,
            Takes::Position => self.position(),
            Takes::Same => {
                let first = n.kids[0].ty.get().map(|t| self.resolve(t.target()));
                let kind = first.map(|t| t.items().filter(|_| t.is_range()).unwrap_or(t));
                let kind = kind.filter(|t| at > 0 && t.is_whole());
                if kind == Some(LEN) {
                    return self.position();
                }
                kind.unwrap_or_else(|| self.fresh_unkinded())
            }
        }
    }

    /// Of what kind the numbers are that a function of the library, called by `n`, gives as those
    /// of 64 bits.
    pub(super) fn given_by_library(&mut self, n: &Node, ret: Ty) -> Ty {
        let (true, Some(Ty::Named(full, _))) = (self.has_kinds, n.target.get()) else {
            return ret;
        };
        let owner = n.val.split_once("::").and_then(|(owner, _)| made_by(owner));
        let first = n.kids.first().and_then(|k| k.ty.get());
        let of = owner.or(first.map(|t| self.resolve(t.target())));
        // A number that was used as a position was asked as the length it is.
        let is_length = full.starts_with("std::u64::") && of.is_some_and(|t| self.is_position(t));
        let of = if is_length { Some(LEN) } else { of };
        let kind = of.and_then(|of| rust_kinds::given(full, &n.val, of));
        // `v.len().saturating_add(limit)` is of the kind that a program wrote for one of them.
        let is_large = |k: &Node| k.ty.get().is_some_and(|t| self.resolve(t) == U64);
        let is_beside = kind == Some(LEN) && n.kids.iter().skip(1).any(is_large);
        let kind = if is_beside { Some(U64) } else { kind };
        ret.map(&mut |t| kind.filter(|_| matches!(t, Ty::I64 | U64)))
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
                (false, true) if u.is_turned => U64,
                (true, false) => rust_kinds::I32,
                (false, true) => LEN,
                (false, false) => Ty::I64,
            };
            self.infer[u.at as usize].get_or_insert(kind);
        }
    }
}
