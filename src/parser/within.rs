//! `(from..to).contains(&x)` as the comparison it stands for. A range is a value only between two
//! whole numbers; Rust asks this of one without an end and of numbers with a point, too.

use crate::ast::{Kind, Node};

/// The name of the value that is asked about where it is worked out only once.
const VALUE: &str = "inside";

/// Whether to read the expression a second time costs nothing and gives the same.
fn is_plain(n: &Node) -> bool {
    match n.kind {
        Kind::Var | Kind::Int | Kind::Float | Kind::Char | Kind::Bool | Kind::Str => true,
        Kind::Field | Kind::Unary | Kind::Index => n.kids.iter().all(is_plain),
        _ => false,
    }
}

fn mentions(n: &Node, name: &str) -> bool {
    n.kind == Kind::Var && n.val.split('.').next() == Some(name)
        || n.kids.iter().any(|k| mentions(k, name))
}

pub(super) fn is_with_point(n: &Node) -> bool {
    n.kind == Kind::Float || n.kind == Kind::Unary && is_with_point(&n.kids[0])
}

/// Whether the text of the range says already that it is no value of its own.
pub(super) fn is_only_asked(range: &Node) -> bool {
    match range.val.as_str() {
        "a..b" | "a..=b" => range.kids.iter().any(is_with_point),
        ".." => false,
        _ => true,
    }
}

/// `from <= x && x < to` for `(from..to).contains(&x)`, or `None` if a name is in the way.
pub(crate) fn compared(range: &Node, x: &Node) -> Option<Node> {
    let mut x = x;
    while x.kind == Kind::Ref {
        x = &x.kids[0];
    }
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(range.span);
    let is_both = range.kids.len() == 2;
    let is_once = is_both && !is_plain(x);
    if is_once && range.kids.iter().any(|end| mentions(end, VALUE)) {
        return None;
    }
    let asked = match is_once {
        true => new(Kind::Var, VALUE, vec![]),
        false => x.clone(),
    };
    let (first, last) = match (range.val.as_str(), range.kids.as_slice()) {
        ("a..b", [a, b]) => (Some(a), Some((b, "<"))),
        ("a..=b", [a, b]) => (Some(a), Some((b, "<="))),
        ("a..", [a]) => (Some(a), None),
        ("..b", [b]) => (None, Some((b, "<"))),
        ("..=b", [b]) => (None, Some((b, "<="))),
        _ => return None,
    };
    let first = first.map(|a| new(Kind::Binary, "<=", vec![a.clone(), asked.clone()]));
    let last = last.map(|(b, op)| new(Kind::Binary, op, vec![asked.clone(), b.clone()]));
    let says = match (first, last) {
        (Some(first), Some(last)) => new(Kind::Binary, "&&", vec![first, last]),
        (first, last) => first.or(last)?,
    };
    if !is_once {
        return Some(says);
    }
    let name = new(Kind::Pattern, VALUE, vec![]);
    let body = new(Kind::Block, "", vec![says]);
    let arm = new(Kind::Arm, "", vec![name, body]);
    Some(new(Kind::Match, "", vec![x.clone(), arm]))
}
