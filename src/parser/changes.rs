//! What Rust changes through a borrow that a function gives it, as in
//! `if let Some(x) = list.iter_mut().find(..)`. Here nothing borrowed is given back, so such a
//! call is read as one that finds the position, and the name as another one for the place.

use crate::ast::{Kind, Node};

use super::habits::{call, is_place};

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

/// Where something is that is to be changed, for a call that gives an `Option<&mut T>`: the
/// key or the position, which may be none, and what it is in.
pub(super) fn place_to_change(n: &Node) -> Option<(Node, Node)> {
    if n.kind != Kind::Call {
        return None;
    }
    let (list, key) = match (n.val.as_str(), n.kids.as_slice()) {
        (".find", [all, found]) if all.kind == Kind::Call && all.val == ".iter_mut" => {
            let list = all.kids[0].clone();
            let key = call(".position", vec![list.clone(), found.clone()]);
            (list, key)
        }
        (".get_mut", [list, key]) => {
            let key = call(".place_of", vec![list.clone(), key.clone()]);
            (list.clone(), key)
        }
        (".last_mut" | ".back_mut", [list]) => {
            (list.clone(), call(".last_place", vec![list.clone()]))
        }
        (".first_mut" | ".front_mut", [list]) => {
            (list.clone(), call(".first_place", vec![list.clone()]))
        }
        _ => return None,
    };
    is_place(&place_of(list.clone())).then(|| (key, place_of(list)))
}

/// The value and the body of an arm `some(x) => { .. }` for something that is to be changed
/// where it is: `x` is then another name for the place.
pub(super) fn changed_where_it_is(pattern: &mut Node, body: &mut Node, list: &Node) -> bool {
    let [inside] = pattern.kids.as_slice() else {
        return false;
    };
    if pattern.val != "some" || inside.kind != Kind::Bind {
        return false;
    }
    let (at, name) = named_place(inside, list);
    pattern.kids = vec![Node::new(Kind::Bind, at, vec![]).at(pattern.span)];
    body.kids.insert(0, name);
    true
}

/// The same place in the condition of an arm: `level.0` is `list[level_at].0` there, and
/// `n` of `(x, n)` is `list[x_at].1`.
pub(super) fn found_in(cond: &mut Node, names: &str, list: &Node) {
    for k in &mut cond.kids {
        found_in(k, names, list);
    }
    if cond.kind != Kind::Var {
        return;
    }
    let first = crate::names::all(names).next().unwrap_or("it");
    let mut parts = cond.val.split('.');
    let root = parts.next();
    let is_it = |text: &str| Some(crate::names::variable(text).0) == root;
    let field = match crate::names::parts(names) {
        Some(all) => match all.iter().position(|p| is_it(p)) {
            Some(at) => Some(at.to_string()),
            None => return,
        },
        None if is_it(names) => None,
        None => return,
    };
    let span = cond.span;
    let at = Node::new(Kind::Var, format!("{first}_at"), vec![]).at(span);
    let place = Node::new(Kind::Index, "", vec![list.clone(), at]).at(span);
    let fields = field.into_iter().chain(parts.map(str::to_string));
    *cond = fields.fold(place, |of, field| {
        Node::new(Kind::Field, field, vec![of]).at(span)
    });
}

/// What the position of `bind` in `list` is called, and `let bind = &mut list[position];`
pub(super) fn named_place(bind: &Node, list: &Node) -> (String, Node) {
    let span = bind.span;
    let first = crate::names::all(&bind.val).next().unwrap_or("it");
    let at = format!("{}_at", first.trim_start_matches("mut "));
    let position = Node::new(Kind::Var, at.clone(), vec![]).at(span);
    let place = Node::new(Kind::Index, "", vec![list.clone(), position]).at(span);
    let unknown = Node::new(Kind::Type, "_", vec![]).at(span);
    let kind = match crate::names::parts(&bind.val) {
        Some(_) => Kind::LetTuple,
        None => Kind::Let,
    };
    let name = Node::new(kind, bind.val.clone(), vec![unknown, lent(place)]).at(span);
    (at, name)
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
