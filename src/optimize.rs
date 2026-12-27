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

/// A call that is inlined can make its caller small enough to be inlined too.
const INLINE_ROUNDS: usize = 4;

/// The items of a project rewritten for a release build.
pub fn program(items: &[Node]) -> Vec<Node> {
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
    drop_unreachable(items)
}

fn calls<'a>(n: &'a Node, out: &mut Vec<&'a str>) {
    if n.kind == Kind::Call {
        out.push(&n.val);
    }
    for k in &n.kids {
        calls(k, out);
    }
}

/// The items without the functions no call chain from `main` reaches.
fn drop_unreachable(items: Vec<Node>) -> Vec<Node> {
    let index: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == Kind::Fn)
        .map(|(i, n)| (n.val.as_str(), i))
        .collect();
    if !index.contains_key("main") {
        return items;
    }
    let mut reached = HashSet::new();
    let mut pending = vec!["main"];
    while let Some(name) = pending.pop() {
        let Some(&i) = index.get(name) else {
            continue;
        };
        if reached.insert(i) {
            calls(&items[i], &mut pending);
        }
    }
    items
        .into_iter()
        .enumerate()
        .filter(|(i, n)| n.kind != Kind::Fn || reached.contains(i))
        .map(|(_, n)| n)
        .collect()
}
