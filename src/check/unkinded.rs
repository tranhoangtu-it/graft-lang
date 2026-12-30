//! Whole numbers of which only their use says what kind they are.
//!
//! In `let port: u16 = text.parse().unwrap_or(0);` the text is read as a `u16`: what is written
//! before the `0` says nothing about a kind, and neither does the `0`. So in a function that makes
//! values by `parse` or `try_into`, a number as it is written is a `Ty::Unkinded`, which goes
//! wherever a whole number can and becomes one of the kind that is called for where it first meets
//! one. If it meets none, it is what it is in Rust when it was read, an `i32`, and an `i64` like all
//! others when it was not.

use crate::ast::{Kind, Node};
use crate::defs::{last_part, Signatures};
use crate::types::{Ty, LEN, RANGE, U64};

use super::context::Cx;
use super::rust_kinds::{self, Takes};
use super::wide::made_by;
use super::Checker;

/// Whether the call makes a value of the type that its place calls for: of a text or of another
/// number, or by a function of the program that can do so for any type.
pub(super) fn is_reading(n: &Node, sigs: &Signatures) -> bool {
    if n.kind != Kind::Call {
        return false;
    }
    let name = n.val.split("::<").next().unwrap_or(&n.val);
    matches!(name, ".parse" | ".try_into")
        || sigs.makes_any(last_part(name.trim_start_matches('.')))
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
            None | Some(Ty::Infer(_) | Ty::Dyn(..)) if self.reads => self.fresh_unkinded(),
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
        if !self.reads || !matches!(ty, Ty::Infer(_) | Ty::Unkinded(_)) {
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
        self.unkinded.push(at);
        Ty::Unkinded(at)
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
            self.positions.push(at);
            return Some(true);
        }
        let in_range = self.in_ranges.contains(&at);
        if let (Ty::Unkinded(other), true) = (other, in_range) {
            self.in_ranges.push(other);
        }
        let fits = other.is_whole() || other.is_wide() && !in_range;
        if fits {
            self.infer[at as usize] = Some(other);
        }
        Some(fits)
    }

    /// What a position or a count is called for as. It is a `usize` in Rust, which is said here
    /// of a number that has no other kind.
    pub(super) fn position(&mut self) -> Ty {
        if !self.reads {
            return Ty::I64;
        }
        let ty = self.fresh_unkinded();
        self.positions.extend(self.unkinded.last().copied());
        ty
    }

    /// Notes that a number is used as a position or a count, for one that has no kind yet.
    pub(super) fn counts(&mut self, ty: Ty) {
        if let Ty::Unkinded(at) = self.resolve(ty) {
            self.positions.push(at);
        }
    }

    /// The type that a function of the library, called by `n`, wants its argument `at` to be. Where
    /// the library takes an `i64`, Rust says more, see `rust_kinds.rs`.
    pub(super) fn asked_by_library(&mut self, n: &Node, at: usize, param: Ty) -> Ty {
        if !self.reads {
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
    pub(super) fn given_by_library(&self, n: &Node, ret: Ty) -> Ty {
        let (true, Some(Ty::Named(full, _))) = (self.reads, n.target.get()) else {
            return ret;
        };
        let owner = n.val.split_once("::").and_then(|(owner, _)| made_by(owner));
        let first = n.kids.first().and_then(|k| k.ty.get());
        let of = owner.or(first.map(|t| self.resolve(t.target())));
        let kind = of.and_then(|of| rust_kinds::given(full, &n.val, of));
        // `v.len().saturating_add(limit)` is of the kind that a program wrote for one of them.
        let is_large = |k: &Node| k.ty.get().is_some_and(|t| self.resolve(t) == U64);
        let is_beside = kind == Some(LEN) && n.kids.iter().skip(1).any(is_large);
        let kind = if is_beside { Some(U64) } else { kind };
        ret.map(&mut |t| kind.filter(|_| matches!(t, Ty::I64 | U64)))
    }

    /// Gives a kind to every number that has none at the end of the function.
    pub(super) fn settle_kinds(&mut self) {
        let say = |cx: &mut Self, at: Ty, kind: Ty| {
            if let Ty::Unkinded(at) = cx.resolve(at) {
                cx.infer[at as usize] = Some(kind);
            }
        };
        // A position that was not read is an `i64` as all of them are.
        let positions: Vec<Ty> = (self.positions.iter())
            .map(|at| self.resolve(Ty::Unkinded(*at)))
            .collect();
        for ty in std::mem::take(&mut self.read) {
            let is_position = positions.contains(&self.resolve(ty));
            let kind = if is_position { U64 } else { rust_kinds::I32 };
            say(self, ty, kind);
        }
        for at in std::mem::take(&mut self.unkinded) {
            say(self, Ty::Unkinded(at), Ty::I64);
        }
    }
}
