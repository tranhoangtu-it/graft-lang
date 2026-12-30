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
            None | Some(Ty::Infer(_)) if self.reads => self.fresh_unkinded(),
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
        if !self.reads || !matches!(ty, Ty::Infer(_)) || !patterns.any(is_number) {
            return ty;
        }
        let number = self.fresh_unkinded();
        self.unify(ty, number);
        number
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
        let (Ty::I64, Some(Ty::Named(full, _))) = (param, n.target.get()) else {
            return param;
        };
        match rust_kinds::taken(full, at) {
            Takes::Kind(kind) => kind,
            Takes::Position => self.position(),
            Takes::Same => {
                let first = n.kids[0].ty.get().map(|t| self.resolve(t.target()));
                let kind = match first {
                    Some(RANGE) => self.kind_of_ends(&n.kids[0]),
                    first => first,
                };
                let kind = kind.filter(|t| at > 0 && t.is_whole());
                kind.unwrap_or_else(|| self.fresh_unkinded())
            }
        }
    }

    /// Of what kind the numbers are that a function of the library, called by `n`, gives as an
    /// `i64`.
    pub(super) fn given_by_library(&self, n: &Node, ret: Ty) -> Ty {
        let (true, Some(Ty::Named(full, _))) = (self.reads, n.target.get()) else {
            return ret;
        };
        let owner = n.val.split_once("::").and_then(|(owner, _)| made_by(owner));
        let first = n.kids.first().and_then(|k| k.ty.get());
        let of = owner.or(first.map(|t| self.resolve(t.target())));
        let kind = of.and_then(|of| rust_kinds::given(full, &n.val, of));
        ret.map(&mut |t| kind.filter(|_| t == Ty::I64))
    }

    /// The kind of the ends of a range, which is written here or where its variable got it.
    fn kind_of_ends(&self, range: &Node) -> Option<Ty> {
        let decl = self.lookup(&range.val).filter(|_| range.kind == Kind::Var);
        let range = match decl.map(|v| self.vars[v].decl) {
            Some(decl) => decl?.kids.get(1)?,
            None => range,
        };
        let ends = range.kids.iter().filter(|_| range.kind == Kind::Range);
        let mut kinds = ends.filter_map(|end| Some(self.resolve(end.ty.get()?)));
        let first = kinds.next()?;
        Some(kinds.fold(first, Ty::with_whole))
    }

    /// Notes that the ends of a range are positions, for a function of the library that takes the
    /// part of a list or a text between them.
    pub(super) fn ends_count(&mut self, range: &Node) {
        if self.reads && range.kind == Kind::Range {
            for end in range.kids.iter().filter_map(|end| end.ty.get()) {
                self.counts(end);
            }
        }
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
