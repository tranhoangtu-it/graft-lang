//! What Rust changes where it is.

use crate::ast::{Kind, Node};

use super::habits::call;

/// `&mut place`
pub(super) fn lent(place: Node) -> Node {
    let span = place.span;
    let place = match place.kind {
        Kind::Ref => return place,
        _ => place,
    };
    Node::new(Kind::Ref, "&mut", vec![place]).at(span)
}

/// The place itself of `&place` and `&mut place`, where it is clear what is done with it.
pub(super) fn place_of(mut n: Node) -> Node {
    while n.kind == Kind::Ref {
        n = n.kids.swap_remove(0);
    }
    n
}

/// Whether it is a part of a list: `v[a..b]`.
pub(super) fn is_part(n: &Node) -> bool {
    n.kind == Kind::Index && n.kids[1].kind == Kind::Range
}

/// Functions that change the elements of a list where they are, so that Rust has them for a
/// part of one as well.
pub(super) fn is_for_part(name: &str) -> bool {
    matches!(
        name,
        "sort"
            | "sort_unstable"
            | "sort_by"
            | "sort_unstable_by"
            | "sort_by_key"
            | "sort_unstable_by_key"
            | "reverse"
            | "fill"
            | "swap"
            | "rotate_left"
            | "rotate_right"
            | "copy_from_slice"
            | "clone_from_slice"
    )
}

/// The start and the end of a range for a list: `a..=b` as `a` and `b + 1`, `..` as all of it.
pub(super) fn ends_of(range: Node, list: &Node) -> [Node; 2] {
    let span = range.span;
    let int = |n: &str| Node::new(Kind::Int, n, vec![]).at(span);
    let mut kids = range.kids.into_iter();
    let from = match range.val.starts_with("..") {
        true => None,
        false => kids.next(),
    };
    let to = match kids.next() {
        Some(last) if range.val.contains('=') => {
            Node::new(Kind::Binary, "+", vec![last, int("1")]).at(span)
        }
        Some(end) => end,
        None => call("len", vec![list.clone()]).at(span),
    };
    [from.unwrap_or_else(|| int("0")), to]
}

/// `change(v[a..b])`: a part of a list is a list of its own here, which goes back to its place
/// when it has been changed.
pub(super) fn in_part(part: Node, change: impl FnOnce(Node) -> Node) -> Node {
    let span = part.span;
    let mut kids = part.kids.into_iter();
    let (Some(list), Some(range)) = (kids.next(), kids.next()) else {
        return change(Node::new(Kind::Block, "", vec![]));
    };
    let ends = ends_of(range, &list);
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let changed = change(new(Kind::Var, "part", vec![]));
    let body = new(
        Kind::Block,
        "",
        vec![new(Kind::ExprStmt, "", vec![changed])],
    );
    let lambda = new(
        Kind::Lambda,
        "",
        vec![new(Kind::Bind, "part", vec![]), body],
    );
    let args = std::iter::once(list).chain(ends).chain([lambda]);
    call(".change_part", args.collect()).at(span)
}

/// A statement that hands a part of a list to a function which changes it:
/// `sort(&mut v[a..b]);`
pub(super) fn with_part(mut n: Node) -> Node {
    let is_one = |k: &Node| k.kind == Kind::Ref && k.val == "&mut" && is_part(&k.kids[0]);
    let mut parts = n.kids.iter().enumerate().filter(|(_, k)| is_one(k));
    let (Some((at, _)), None, Kind::Call) = (parts.next(), parts.next(), n.kind) else {
        return n;
    };
    let mut lent_part = n.kids[at].clone();
    let part = lent_part.kids.swap_remove(0);
    in_part(part, |part| {
        n.kids[at] = lent(part);
        n
    })
}

/// `v.iter_mut().enumerate().for_each(|(i, x)| ..);` is a loop.
pub(super) fn as_loop(n: Node) -> Result<Node, Node> {
    fn leaves(n: &Node) -> bool {
        n.kind == Kind::Return || n.kind != Kind::Lambda && n.kids.iter().any(leaves)
    }
    let is_each = n.kind == Kind::Call && n.val == ".for_each" && n.kids.len() == 2;
    let of = |n: &Node, name: &str| n.kind == Kind::Call && n.val == name && n.kids.len() == 1;
    let beside = |n: &Node| n.kind == Kind::Call && n.val == ".zip" && of(&n.kids[0], ".iter_mut");
    let fits = is_each
        && (of(&n.kids[0], ".enumerate") && of(&n.kids[0].kids[0], ".iter_mut")
            || beside(&n.kids[0]))
        && n.kids[1].kind == Kind::Lambda
        && n.kids[1].kids.len() == 2
        && !leaves(&n.kids[1].kids[1]);
    if !fits {
        return Err(n);
    }
    let span = n.span;
    let mut kids = n.kids.into_iter();
    let (Some(items), Some(lambda)) = (kids.next(), kids.next()) else {
        return Err(Node::new(Kind::Block, "", vec![]));
    };
    let names = lambda.kids[0].val.clone();
    let mut body = lambda.kids[1].clone();
    let (names, items) = match super::elements::in_loop(names, items) {
        Ok((names, positions, places)) => {
            body.kids.splice(0..0, places);
            (names, positions)
        }
        Err((names, items)) => changed_in_loop(names, items),
    };
    let mut each = Node::new(Kind::ForEach, names, vec![items, body]).at(span);
    super::settle::plain_loop(&mut each);
    Ok(each)
}

/// The names and the list of a loop that changes what is in it.
pub(super) fn changed_in_loop(names: String, items: Node) -> (String, Node) {
    let of = |n: &Node, name: &str| n.kind == Kind::Call && n.val == name && n.kids.len() == 1;
    if of(&items, ".iter_mut") {
        return (names, lent(place_of(items.kids[0].clone())));
    }
    if of(&items, ".values_mut") {
        return (
            format!("(_, {names})"),
            lent(place_of(items.kids[0].clone())),
        );
    }
    if of(&items, ".enumerate") && of(&items.kids[0], ".iter_mut") {
        let list = lent(place_of(items.kids[0].kids[0].clone()));
        return (names, call(".enumerate", vec![list]).at(items.span));
    }
    (names, items)
}
