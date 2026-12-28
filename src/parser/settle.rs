//! Blocks that end in an expression without `;`.
//!
//! In the body of a function such an expression is what the function returns, and
//! the tree says so with a `Return`. In an `if` or a `match` that is used as a
//! value it is the value and stays as it is. Anywhere else nobody takes it, and it
//! becomes a plain statement.

use std::mem;

use crate::ast::{is_value, Kind, Node};

#[derive(Clone, Copy, PartialEq)]
enum Tail {
    Nobody,
    Value,
    Return,
}

/// Gives every block of an item the one form its last expression has in the tree.
pub fn settle(item: &mut Node) {
    match item.kind {
        Kind::Fn => {
            let returns = item.kids[1].val != "unit";
            let tail = if returns { Tail::Return } else { Tail::Nobody };
            block(&mut item.kids[3], tail);
        }
        Kind::Const => expr(&mut item.kids[1]),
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
                if let Some(body) = arm.kids.last_mut() {
                    block(body, tail);
                }
            }
        }
        _ => {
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

/// The blocks inside an expression.
fn expr(n: &mut Node) {
    if matches!(n.kind, Kind::If | Kind::Match) {
        stmt(n, Tail::Value);
        return;
    }
    for k in &mut n.kids {
        expr(k);
    }
}
