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
