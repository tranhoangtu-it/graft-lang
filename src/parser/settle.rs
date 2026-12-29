//! Blocks that end in an expression without `;`.
//!
//! In the body of a function such an expression is what the function returns, and
//! the tree says so with a `Return`. In an `if` or a `match` that is used as a
//! value it is the value and stays as it is. Anywhere else nobody takes it, and it
//! becomes a plain statement.
//!
//! `return if a { 1 } else { 2 };` returns from the branches, so that it is the same as
//! the `if` without the `return` at the end of a function. And `main` may always print,
//! so it does not say so.

use std::mem;

use crate::ast::{is_value, Kind, Node};
use crate::names;
use crate::template;
use crate::types::is_tuple;

use super::{changes, habits};

#[derive(Clone, Copy, PartialEq)]
enum Tail {
    Nobody,
    Value,
    Return,
}

/// Gives an item that was put together from pieces the one form it has in the tree.
pub fn settle(item: &mut Node) {
    settle_blocks(item);
    if item.kind == Kind::Fn {
        super::handles::settle_stars(item);
    }
}

/// Gives every block of an item the one form its last expression has in the tree.
pub(super) fn settle_blocks(item: &mut Node) {
    match item.kind {
        Kind::Fn => {
            if item.val == "main" {
                item.kids[2].kids.retain(|e| e.val != "io");
            }
            let returns = item.kids[1].val != "unit";
            let tail = if returns { Tail::Return } else { Tail::Nobody };
            block(&mut item.kids[3], tail);
        }
        Kind::Const => {
            if let Some(value) = item.kids.pop() {
                item.kids.push(habits::looked_at(value));
            }
            expr(&mut item.kids[1]);
        }
        _ => {}
    }
}

fn wrap(kind: Kind, mut value: Node) -> Node {
    let comments = mem::take(&mut value.comments);
    let span = value.span;
    Node::new(kind, "", vec![value])
        .at(span)
        .with_comments(comments)
}

fn block(b: &mut Node, tail: Tail) {
    let count = b.kids.len();
    for (i, s) in b.kids.iter_mut().enumerate() {
        let last = i + 1 == count;
        if s.kind == Kind::Return && s.kids.first().is_some_and(has_branches) {
            let comments = mem::take(&mut s.comments);
            let value = s.kids.swap_remove(0);
            *s = value.with_comments(comments);
            stmt(s, Tail::Return);
            continue;
        }
        if !is_value(s) {
            stmt(s, if last { tail } else { Tail::Nobody });
            continue;
        }
        expr(s);
        let kind = match tail {
            Tail::Value => continue,
            Tail::Return => Kind::Return,
            Tail::Nobody => Kind::ExprStmt,
        };
        let value = mem::replace(s, Node::new(Kind::Block, "", vec![]));
        *s = wrap(kind, value);
    }
}

/// Whether it is an `if` or a `match` with a value.
fn has_branches(n: &Node) -> bool {
    n.kind == Kind::Match || n.kind == Kind::If && n.kids.len() == 3
}

fn stmt(s: &mut Node, tail: Tail) {
    match s.kind {
        Kind::If => {
            // Without `else` there is no value to hand on.
            let tail = if s.kids.len() == 3 {
                tail
            } else {
                Tail::Nobody
            };
            expr(&mut s.kids[0]);
            for part in &mut s.kids[1..] {
                if part.kind == Kind::If {
                    stmt(part, tail);
                } else {
                    block(part, tail);
                }
            }
        }
        Kind::Match => {
            expr(&mut s.kids[0]);
            for arm in &mut s.kids[1..] {
                if let Some((body, before)) = arm.kids.split_last_mut() {
                    block(body, tail);
                    if let Some(guard) = before.last_mut().filter(|g| g.kind == Kind::Guard) {
                        expr(&mut guard.kids[0]);
                    }
                }
            }
        }
        Kind::Labeled => stmt(&mut s.kids[0], Tail::Nobody),
        _ => {
            if s.kind == Kind::ForEach {
                plain_loop(s);
            }
            // What a variable gets is its own.
            let gets = matches!(
                s.kind,
                Kind::LetMut | Kind::Assign | Kind::AssignIndex | Kind::AssignTuple
            );
            if gets {
                if let Some(value) = s.kids.pop() {
                    s.kids.push(habits::copied(value));
                }
            }
            for k in &mut s.kids {
                if k.kind == Kind::Block {
                    block(k, Tail::Nobody);
                } else {
                    expr(k);
                }
            }
        }
    }
}

/// `for i in (0..n)` is `for i in 0..n`, and `for (i, x) in v.enumerate()` is `for i, x in v`.
pub(super) fn plain_loop(s: &mut Node) {
    let [items, _] = s.kids.as_mut_slice() else {
        return;
    };
    if items.kind == Kind::Range && items.kids.len() == 2 && !s.val.contains(',') {
        s.kind = match items.val.as_str() {
            "a..=b" => Kind::ForThrough,
            _ => Kind::ForRange,
        };
        let ends = mem::take(&mut items.kids);
        s.kids.splice(0..1, ends);
        return;
    }
    if items.kind == Kind::Call && items.val == ".enumerate" && items.kids.len() == 1 {
        if let Some([i, x]) = names::parts(&s.val).as_deref() {
            s.val = format!("{i}, {x}");
            let list = items.kids.swap_remove(0);
            s.kids[0] = list;
        }
    }
}

/// The blocks inside an expression.
fn expr(n: &mut Node) {
    if n.kind == Kind::StructLit && is_tuple(&n.val) {
        // Whatever a patch called them, the values of a tuple are numbered.
        for (i, part) in n.kids.iter_mut().enumerate() {
            part.val = i.to_string();
        }
    }
    if matches!(n.kind, Kind::If | Kind::Match) {
        stmt(n, Tail::Value);
        return;
    }
    if n.kind == Kind::Loop {
        block(&mut n.kids[0], Tail::Nobody);
        return;
    }
    if n.kind == Kind::Lambda {
        if let Some(body) = n.kids.last_mut() {
            block(body, Tail::Value);
        }
        return;
    }
    // What a function, a field or an index belongs to is the place itself.
    let has_base = matches!(n.kind, Kind::Index | Kind::Field)
        || n.kind == Kind::Call && n.val.starts_with('.');
    if has_base && n.kids[0].kind == Kind::Ref {
        let base = changes::place_of(n.kids.remove(0));
        n.kids.insert(0, base);
    }
    if matches!(n.kind, Kind::Binary | Kind::Index) {
        let from = usize::from(n.kind == Kind::Index);
        let sides = n.kids.split_off(from);
        n.kids.extend(sides.into_iter().map(habits::looked_at));
    }
    for k in &mut n.kids {
        expr(k);
    }
    if n.kind == Kind::Call {
        template::take_names_out(&n.val, &mut n.kids);
    }
}
