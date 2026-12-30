//! Chains about values whose end shows, because something in them has a function `drop`. In Rust
//! each of these goes away as soon as nobody needs it any more, before the next one is asked for.
//! A list of all of them would keep them too long, and there is no copy that it could have.

use crate::ast::{Kind, Node};
use crate::defs::Signatures;
use crate::types::Ty;

use super::turns::{come_in_turn, in_chain, in_turn, through};

/// The functions whose own function makes the values.
const MAKES: [&str; 4] = ["map", "filter_map", "flat_map", "map_while"];

/// Those that go through a chain from its end or more than once, for which a list is made.
const NEED_A_LIST: [&str; 6] = ["rev", "rposition", "rfind", "nth_back", "cycle", "peekable"];

/// The function that a call for lists is about, if it takes the values of a chain as they come.
fn of_lists(n: &Node) -> Option<&'static str> {
    let is_chain = matches!(n.target.get(), Some(Ty::Named(f, _)) if f.starts_with("std::iter::"));
    in_chain(n).filter(|f| !is_chain && !NEED_A_LIST.contains(f))
}

/// Whether a call for lists is about values with a function `drop`, of which there are no
/// copies, that nobody else has: they come one by one then, and no list is made of another
/// one. `ty` gives the type of a node.
pub(super) fn takes_values_over(
    n: &Node,
    sigs: &Signatures,
    ty: &impl Fn(&Node) -> Option<Ty>,
) -> bool {
    if !sigs.has_destructors() {
        return false;
    }
    let Some(function) = of_lists(n) else {
        return false;
    };
    let has_drop = |list: &Node| {
        let elem = ty(list).and_then(|t| super::chained(t.target()).or(t.target().element()));
        elem.is_some_and(|e| sigs.with_drop(e).is_some())
    };
    let is_made = |list: &Node| {
        let mut first = list;
        while let (Some(function), Some(before)) = (of_lists(first), first.kids.first()) {
            if MAKES.contains(&function) {
                return true;
            }
            first = before;
        }
        let is_lent = matches!(ty(first), Some(Ty::Ref(..) | Ty::Slice(..)));
        !is_lent && first.kind != Kind::Ref && !crate::lower::is_place(first)
    };
    let beside = n.kids.get(1).filter(|_| function == "zip");
    n.kids.first().is_some_and(|v| has_drop(v) && is_made(v))
        && beside.is_none_or(|v| !has_drop(v) || is_made(v))
}

/// Whether a function of a chain of calls for lists makes values whose end shows.
fn makes_ended(n: &Node, sigs: &Signatures, ty: &impl Fn(&Node) -> Option<Ty>) -> bool {
    let Some(function) = of_lists(n) else {
        return false;
    };
    let elem = ty(n).filter(|_| MAKES.contains(&function));
    let elem = elem.and_then(|t| t.element());
    elem.is_some_and(|e| sigs.shows_end(e))
        || n.kids.first().is_some_and(|k| makes_ended(k, sigs, ty))
}

/// Whether values whose end shows go through a chain that ends in `n`, so that they have to come
/// one after the other.
pub(crate) fn ends_one_by_one(
    n: &Node,
    sigs: &Signatures,
    ty: &impl Fn(&Node) -> Option<Ty>,
) -> bool {
    sigs.has_destructors() && (takes_values_over(n, sigs, ty) || makes_ended(n, sigs, ty))
}

/// The parts of a chain that end in `n` and that its values come from, with whether somebody takes
/// the values over there or only looks at them. `is_taken` says so of the values of `n` itself.
fn sources<'n>(n: &'n Node, is_taken: bool, sigs: &Signatures, found: &mut Vec<(&'n Node, bool)>) {
    let n = through(n);
    let Some(function) = in_chain(n) else {
        return found.push((n, is_taken));
    };
    let looks = |at: usize| {
        let sig = match n.target.get() {
            Some(Ty::Named(full, _)) => sigs.function(full),
            _ => None,
        };
        let param = sig.and_then(|s| s.params.get(at).copied());
        matches!(param, Some(Ty::Fn([.., Ty::Ref(..)], _)))
    };
    let is_taken = match function {
        "map" | "filter_map" | "flat_map" | "map_while" => !looks(1),
        "any" | "all" | "position" | "find_map" | "for_each" => !looks(1),
        "fold" => !looks(2),
        "filter" | "take" | "skip" | "take_while" | "skip_while" | "step_by" | "enumerate"
        | "zip" | "zip_from" | "chain" | "inspect" | "rev" => is_taken,
        _ => true,
    };
    sources(&n.kids[0], is_taken, sigs, found);
    if matches!(function, "zip" | "chain") {
        sources(&n.kids[1], is_taken, sigs, found);
    }
}

/// The calls between a list and the function of a call for lists that gets its elements, if they
/// are looked at there one after the other: none of these makes a copy of one.
pub(super) fn lending_steps<'n>(n: &'n Node, sigs: &Signatures) -> Vec<&'n Node> {
    fn picked<'n>(n: &'n Node, found: &mut Vec<&'n Node>) -> bool {
        let n = through(n);
        let sides = match in_chain(n) {
            None => return true,
            Some(
                "filter" | "take" | "skip" | "take_while" | "skip_while" | "step_by" | "enumerate"
                | "inspect" | "rev",
            ) => 1,
            Some("zip" | "chain") => 2,
            Some(_) => return false,
        };
        found.push(n);
        n.kids[..sides].iter().all(|k| picked(k, found))
    }
    let Some(first) = n.kids.first() else {
        return Vec::new();
    };
    let is_chain = first
        .ty
        .get()
        .is_some_and(|ty| super::chained(ty).is_some());
    let mut found = Vec::new();
    match (is_chain || in_turn(n, sigs).is_some()) && picked(first, &mut found) {
        true => found,
        false => Vec::new(),
    }
}

/// Whether a call for lists goes through elements where they are, one after the other, and nobody
/// gets a copy of one that has a function `drop`. Then `rest` gets what is left to be looked at:
/// where the elements come from, and what the functions of the chain are given.
pub(super) fn looks_only<'n>(n: &'n Node, sigs: &Signatures, rest: &mut Vec<&'n Node>) -> bool {
    // The values are only counted.
    let is_len = matches!(n.target.get(), Some(Ty::Named("std::len", _)));
    let (chain, is_taken) = match n.kids.first() {
        Some(list) if n.kind == Kind::Call && is_len => (list, false),
        _ => (n, true),
    };
    let is_told = match is_len {
        true => come_in_turn(chain, sigs),
        false => in_turn(chain, sigs).is_some(),
    };
    if !is_told {
        return false;
    }
    let mut from = Vec::new();
    sources(chain, is_taken, sigs, &mut from);
    let is_copied = |(list, is_taken): &(&Node, bool)| {
        let elem = list.ty.get().and_then(|t| t.target().element());
        *is_taken && elem.is_some_and(|e| sigs.with_drop(e).is_some())
    };
    if from.iter().any(is_copied) {
        return false;
    }
    let mut pending = vec![chain];
    while let Some(n) = pending.pop() {
        let n = through(n);
        let Some(function) = in_chain(n) else {
            rest.push(n);
            continue;
        };
        let sides = if matches!(function, "zip" | "chain") {
            2
        } else {
            1
        };
        pending.extend(&n.kids[..sides]);
        rest.extend(&n.kids[sides..]);
    }
    true
}
