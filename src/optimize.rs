//! The release tier: rewrites of the checked tree that `graft build --release`
//! runs between the check and code generation.
//!
//! - constant folding, identities and branches that never run (`fold`),
//! - inlining of small functions made of one `return` (`inline`),
//! - removal of the functions `main` can no longer reach.
//!
//! The rewrites keep what a program can observe, its output and whether it traps,
//! and nothing else: the debug tier and this one run the same differential tests
//! against the reference interpreter. Inlining makes a function's code depend on
//! its callees' bodies, which the incremental session's cache does not track, so
//! this tier is for builds, not for the edit loop.

mod fold;
mod inline;

use std::collections::{HashMap, HashSet};

use crate::ast::{Kind, Node};
use crate::defs::{is_implied, last_part, own_part};
use crate::types::{Ty, U64};

/// What `a op b` is for whole numbers: they wrap, and a shift counts modulo 64. A
/// comparison is 0 or 1. `None` for a division by zero and other operators.
pub(crate) fn int_op(op: &str, a: i64, b: i64, kind: Ty) -> Option<i64> {
    let shift = (b & 63) as u32;
    let (x, y) = (a as u64, b as u64);
    if kind == U64 {
        // Where a number without a sign makes a difference.
        let found = match op {
            "/" => x.checked_div(y)? as i64,
            "%" => x.checked_rem(y)? as i64,
            ">>" => x.wrapping_shr(shift) as i64,
            "<" => i64::from(x < y),
            "<=" => i64::from(x <= y),
            ">" => i64::from(x > y),
            ">=" => i64::from(x >= y),
            _ => return int_op(op, a, b, Ty::I64),
        };
        return Some(found);
    }
    if let ("<<", Ty::Int(kind)) = (op, kind) {
        return Some(kind.fit(a.wrapping_shl(shift)));
    }
    Some(match op {
        "+" => a.wrapping_add(b),
        "-" => a.wrapping_sub(b),
        "*" => a.wrapping_mul(b),
        "/" if b != 0 => a.wrapping_div(b),
        "%" if b != 0 => a.wrapping_rem(b),
        "&" => a & b,
        "|" => a | b,
        "^" => a ^ b,
        "<<" => a.wrapping_shl(shift),
        ">>" => a.wrapping_shr(shift),
        "==" => i64::from(a == b),
        "!=" => i64::from(a != b),
        "<" => i64::from(a < b),
        "<=" => i64::from(a <= b),
        ">" => i64::from(a > b),
        ">=" => i64::from(a >= b),
        _ => return None,
    })
}

/// A call that is inlined can make its caller small enough to be inlined too.
const INLINE_ROUNDS: usize = 4;

/// The items of a checked project rewritten for a release build of the program that
/// starts with `entry`.
pub fn program(items: &[Node], entry: &str) -> Vec<Node> {
    let mut items = items.to_vec();
    for f in items.iter_mut().filter(|n| n.kind == Kind::Fn) {
        fold::function(f);
    }
    for _ in 0..INLINE_ROUNDS {
        let candidates = inline::candidates(&items);
        if candidates.is_empty() {
            break;
        }
        let mut changed = false;
        for f in items.iter_mut().filter(|n| n.kind == Kind::Fn) {
            if inline::function(f, &candidates) {
                fold::function(f);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    drop_unreachable(items, entry)
}

/// The functions the code of `n` names.
fn calls(n: &Node, out: &mut Vec<&'static str>) {
    if let Some(Ty::Named(name, _)) = n.target.get() {
        out.push(name);
    }
    for k in &n.kids {
        calls(k, out);
    }
}

/// The items without the functions no call chain from `entry` reaches.
fn drop_unreachable(items: Vec<Node>, entry: &str) -> Vec<Node> {
    let index: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == Kind::Fn)
        .map(|(i, n)| (n.val.as_str(), i))
        .collect();
    let Some(&start) = index.get(entry) else {
        return items;
    };
    // What printing, comparing and making a value of the type calls, which no code names.
    let mut reached = HashSet::new();
    let mut pending = vec![start];
    // The functions a trait asks for are found by the type of a value.
    let traits = items.iter().filter(|i| i.kind == Kind::Trait);
    let asked: HashSet<&str> = traits
        .flat_map(|t| t.kids.iter().filter(|m| m.kind == Kind::Fn))
        .map(|m| m.val.as_str())
        .collect();
    let is_asked =
        |name: &str| own_part(name) != last_part(name) && asked.contains(last_part(name));
    let implied = index.iter().filter(|(n, _)| is_implied(n) || is_asked(n));
    pending.extend(implied.map(|(_, i)| *i));
    while let Some(i) = pending.pop() {
        if reached.insert(i) {
            let mut names = Vec::new();
            calls(&items[i], &mut names);
            pending.extend(names.iter().filter_map(|n| index.get(n)));
        }
    }
    items
        .into_iter()
        .enumerate()
        .filter(|(i, n)| n.kind != Kind::Fn || reached.contains(i))
        .map(|(_, n)| n)
        .collect()
}
