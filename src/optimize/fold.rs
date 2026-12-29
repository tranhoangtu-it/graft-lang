//! Constant folding, identities and branches that can never run.
//!
//! Integers wrap, and a division by a constant zero is left alone so it still
//! traps at run time. An expression is only dropped when evaluating it can
//! neither call a function nor trap (`is_simple`); otherwise the program would
//! lose something it could observe.

use crate::ast::{Kind, Node};
use crate::check::literal;
use crate::types::Ty;

/// What a literal expression stands for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Lit {
    Int(i64),
    Bool(bool),
}

/// The value of a literal, a negated literal or an inverted one. A whole number
/// that stands for an `f64` is not one of them.
pub(super) fn lit(n: &Node) -> Option<Lit> {
    if n.ty.get().is_some_and(Ty::has_point) {
        return None;
    }
    match (n.kind, n.val.as_str()) {
        (Kind::Int | Kind::Char, _) => literal(n).map(Lit::Int),
        (Kind::Bool, text) => Some(Lit::Bool(text == "true")),
        (Kind::Unary, op) => match (op, lit(&n.kids[0])?) {
            ("-", Lit::Int(v)) => Some(Lit::Int(v.wrapping_neg())),
            ("!", Lit::Int(v)) => Some(Lit::Int(match n.ty.get() {
                Some(Ty::Int(kind)) => kind.fit(!v),
                _ => !v,
            })),
            ("!", Lit::Bool(b)) => Some(Lit::Bool(!b)),
            _ => None,
        },
        _ => None,
    }
}

/// The canonical node for a literal: a negative integer is `-` applied to its
/// magnitude, the way the parser reads it. It takes the place of `old`.
fn lit_node(l: Lit, old: &Node) -> Node {
    let mut node = match l {
        Lit::Bool(b) => Node::new(Kind::Bool, b.to_string(), Vec::new()),
        Lit::Int(v) if v >= 0 => Node::new(Kind::Int, v.to_string(), Vec::new()),
        Lit::Int(v) => {
            let mut magnitude = Node::new(Kind::Int, v.unsigned_abs().to_string(), Vec::new());
            magnitude.ty = old.ty.clone();
            Node::new(Kind::Unary, "-", vec![magnitude])
        }
    };
    node.ty = old.ty.clone();
    node.line = old.line.clone();
    node.at(old.span)
}

/// Whether evaluating the expression calls a function.
pub(super) fn has_call(n: &Node) -> bool {
    n.kind == Kind::Call || n.kids.iter().any(has_call)
}

/// Whether the expression is free of calls and traps, so evaluating it twice,
/// once or not at all cannot be seen.
pub(super) fn is_simple(n: &Node) -> bool {
    match n.kind {
        Kind::Int | Kind::Bool | Kind::Char | Kind::Float | Kind::Var => true,
        Kind::Unary => is_simple(&n.kids[0]),
        Kind::Binary => {
            let divides = matches!(n.val.as_str(), "/" | "%");
            let safe = !divides || matches!(lit(&n.kids[1]), Some(Lit::Int(d)) if d != 0);
            safe && is_simple(&n.kids[0]) && is_simple(&n.kids[1])
        }
        _ => false,
    }
}

/// Folds every expression and statement of the function body in place.
pub(super) fn function(f: &mut Node) {
    node(&mut f.kids[3]);
}

fn node(n: &mut Node) {
    for k in &mut n.kids {
        node(k);
    }
    match n.kind {
        Kind::Unary => unary(n),
        Kind::Binary => binary(n),
        Kind::If => branch(n),
        Kind::Block => n.kids.retain(|s| !never_runs(s)),
        _ => {}
    }
}

fn unary(n: &mut Node) {
    let canonical = n.val == "-" && n.kids[0].kind == Kind::Int;
    if !canonical {
        if let Some(l) = lit(n) {
            *n = lit_node(l, n);
            return;
        }
    }
    // `- -x` and `!!x` are `x`.
    if n.kids[0].kind == Kind::Unary && n.kids[0].val == n.val {
        let inner = n.kids[0].kids.remove(0);
        *n = inner;
    }
}

fn binary(n: &mut Node) {
    if matches!(n.ty.get(), Some(Ty::Named(..))) {
        // `x * 1` is a new number, `x` the one that is there.
        return;
    }
    let (l, r) = (lit(&n.kids[0]), lit(&n.kids[1]));
    if let (Some(a), Some(b)) = (l, r) {
        // The types of the operands say what is meant.
        let kind = |i: usize| n.kids[i].ty.get().unwrap_or(Ty::I64);
        let kind = match n.val.as_str() {
            "<<" | ">>" => kind(0),
            _ => kind(0).with_whole(kind(1)),
        };
        if let Some(v) = apply(&n.val, a, b, kind) {
            *n = lit_node(v, n);
            return;
        }
    }
    match n.val.as_str() {
        "&&" | "||" => short_circuit(n, l, r),
        _ => identity(n, l, r),
    }
}

fn apply(op: &str, a: Lit, b: Lit, kind: Ty) -> Option<Lit> {
    let compares = matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=");
    match (a, b) {
        (Lit::Int(x), Lit::Int(y)) => {
            let v = super::int_op(op, x, y, kind)?;
            Some(if compares {
                Lit::Bool(v != 0)
            } else {
                Lit::Int(v)
            })
        }
        (Lit::Bool(p), Lit::Bool(q)) => match op {
            "&&" => Some(Lit::Bool(p && q)),
            "||" => Some(Lit::Bool(p || q)),
            _ if compares => {
                let v = super::int_op(op, i64::from(p), i64::from(q), Ty::I64)?;
                Some(Lit::Bool(v != 0))
            }
            _ => None,
        },
        _ => None,
    }
}

/// `a && b` and `a || b` when one side is a literal. The left side is always
/// evaluated first, so only a literal left side can skip the right one.
fn short_circuit(n: &mut Node, l: Option<Lit>, r: Option<Lit>) {
    let is_and = n.val == "&&";
    match (l, r) {
        (Some(Lit::Bool(p)), _) if p == is_and => *n = n.kids.remove(1),
        (Some(Lit::Bool(p)), _) => *n = lit_node(Lit::Bool(p), n),
        (None, Some(Lit::Bool(q))) if q == is_and => *n = n.kids.remove(0),
        _ => {}
    }
}

/// `x + 0`, `x * 1`, `x / 1` and friends.
fn identity(n: &mut Node, l: Option<Lit>, r: Option<Lit>) {
    let is = |v: Option<Lit>, k: i64| v == Some(Lit::Int(k));
    let keep_left = match n.val.as_str() {
        "+" | "-" => is(r, 0),
        "*" | "/" => is(r, 1),
        _ => false,
    };
    let keep_right = match n.val.as_str() {
        "+" => is(l, 0),
        "*" => is(l, 1),
        _ => false,
    };
    let zero = match n.val.as_str() {
        "*" => (is(r, 0) && is_simple(&n.kids[0])) || (is(l, 0) && is_simple(&n.kids[1])),
        "%" => is(r, 1) && is_simple(&n.kids[0]),
        _ => false,
    };
    if keep_left {
        *n = n.kids.remove(0);
    } else if keep_right {
        *n = n.kids.remove(1);
    } else if zero {
        *n = lit_node(Lit::Int(0), n);
    }
}

/// A statement that does nothing: an `if` with no `else` that can never be taken,
/// or a loop that never starts.
fn never_runs(s: &Node) -> bool {
    let off = |c: &Node| lit(c) == Some(Lit::Bool(false));
    match s.kind {
        Kind::If => s.kids.len() == 2 && off(&s.kids[0]),
        Kind::While => off(&s.kids[0]),
        _ => false,
    }
}

/// An `if` on a literal keeps only the side that runs. One that is a value needs
/// both sides in the tree.
fn branch(n: &mut Node) {
    if n.ty.get().is_some_and(|ty| ty != Ty::Unit) {
        return;
    }
    if n.kids.len() == 3 && never_runs(&n.kids[2]) {
        n.kids.pop();
    }
    match lit(&n.kids[0]) {
        Some(Lit::Bool(true)) => n.kids.truncate(2),
        Some(Lit::Bool(false)) if n.kids.len() == 3 => {
            let otherwise = n.kids.remove(2);
            if otherwise.kind == Kind::If {
                *n = otherwise;
            } else {
                n.kids = vec![lit_node(Lit::Bool(true), &n.kids[0]), otherwise];
            }
        }
        _ => {}
    }
}
