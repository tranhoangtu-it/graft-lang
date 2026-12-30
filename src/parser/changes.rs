//! What Rust changes where it is.

use crate::ast::{Kind, Node};
use crate::names;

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

/// Whether something is made on the spot and only looked at, as in `(&make()).map(f)`: it stays
/// until the statement is over, where `make().map(f)` takes it apart.
pub(super) fn is_new_lent(n: &Node) -> bool {
    let is_made = |n: &Node| matches!(n.kind, Kind::Call | Kind::ArrayLit | Kind::ArrayRepeat);
    n.kind == Kind::Ref && n.val == "&" && is_made(&n.kids[0])
}

/// Whether it is a part of a list: `v[a..b]`.
pub(super) fn is_part(n: &Node) -> bool {
    n.kind == Kind::Index && n.kids[1].kind == Kind::Range
}

/// Functions that change the elements of a list where they are, so that Rust has them for a
/// part of one as well.
pub(crate) fn is_for_part(name: &str) -> bool {
    matches!(
        name,
        "sort"
            | "sort_unstable"
            | "sort_by"
            | "sort_unstable_by"
            | "sort_by_key"
            | "sort_unstable_by_key"
            | "sort_by_cached_key"
            | "reverse"
            | "fill"
            | "swap"
            | "rotate_left"
            | "rotate_right"
            | "copy_from_slice"
            | "clone_from_slice"
            | "first_mut"
            | "last_mut"
            | "select_nth_unstable"
            | "change_each"
            | "swap_with_slice"
    )
}

/// Whether a function of this name changes what it is called on, for all that Rust has it for.
/// Then it adds an entry to a map by itself.
pub(super) fn is_known_change(name: &str) -> bool {
    is_for_part(name)
        || name.ends_with("_mut")
        || matches!(
            name,
            "push"
                | "push_str"
                | "push_back"
                | "push_front"
                | "insert"
                | "insert_str"
                | "extend"
                | "extend_from_slice"
                | "append"
                | "entry"
                | "pop"
                | "pop_front"
                | "pop_back"
                | "pop_first"
                | "pop_last"
                | "remove"
                | "swap_remove"
                | "clear"
                | "truncate"
                | "retain"
                | "dedup"
                | "dedup_by_key"
                | "resize"
                | "drain"
                | "splice"
                | "split_off"
                | "get_or_insert"
                | "get_or_insert_with"
                | "add_assign"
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

/// `v.iter_mut().enumerate().for_each(|(i, x)| ..);` is a loop.
pub(super) fn as_loop(n: &Node, has_maps: bool) -> Option<Node> {
    fn leaves(n: &Node) -> bool {
        n.kind == Kind::Return || n.kind != Kind::Lambda && n.kids.iter().any(leaves)
    }
    let is_each = n.kind == Kind::Call && n.val == ".for_each" && n.kids.len() == 2;
    // Of a list each element is changed by itself, see `elements.rs`; an entry of a map has two
    // parts, one of which changes.
    let is_entry = has_maps && n.kind == Kind::Call && n.val == ".change_each";
    let of = |n: &Node, name: &str| n.kind == Kind::Call && n.val == name && n.kids.len() == 1;
    let beside = |n: &Node| n.kind == Kind::Call && n.val == ".zip" && of(&n.kids[0], ".iter_mut");
    // `|(key, value)| ..`
    let takes_a_pair = |f: &Node| {
        let names = f.kids.first().and_then(|b| names::parts(&b.val));
        names.is_some_and(|parts| parts.len() == 2)
    };
    let fits = (is_entry && takes_a_pair(&n.kids[1])
        || is_each
            && (of(&n.kids[0], ".enumerate") && of(&n.kids[0].kids[0], ".iter_mut")
                || beside(&n.kids[0])))
        && n.kids[1].kind == Kind::Lambda
        && n.kids[1].kids.len() == 2
        && !leaves(&n.kids[1].kids[1]);
    if !fits {
        return None;
    }
    let (items, lambda) = (&n.kids[0], &n.kids[1]);
    let names = &lambda.kids[0].val;
    let mut body = lambda.kids[1].clone();
    let (names, items) = match super::elements::in_loop(names, items, Some(&body)) {
        Some((names, mut positions, places)) => {
            if let Some(list) = super::elements::list_of(&items.kids).filter(|_| has_maps) {
                super::elements::of_list(&mut positions, &list);
            }
            body.kids.splice(0..0, places);
            (names, positions)
        }
        // The list of `m.change_each(f)` has no mark that it changes, which a loop needs.
        None if is_entry => (names.clone(), lent(place_of(items.clone()))),
        None => changed_in_loop(names.clone(), items.clone()),
    };
    let mut each = Node::new(Kind::ForEach, names, vec![items, body]).at(n.span);
    super::settle::plain_loop(&mut each, has_maps);
    Some(each)
}

/// `for p in [&mut a, &mut b] { p.x += 1; }` as its body for one place after the other: no list
/// can hold them. `[a, b]` holds places too when the body changes `p`, which has no `mut`. `None`
/// for any other loop, and for one that something leaves early.
pub(super) fn for_each_place(name: &str, items: &Node, body: &Node) -> Option<Node> {
    fn leaves(n: &Node) -> bool {
        matches!(n.kind, Kind::Break | Kind::Continue) || n.kids.iter().any(leaves)
    }
    fn changes(n: &Node, name: &str) -> bool {
        let is_it = matches!(n.kind, Kind::Assign) && n.val.split('.').next() == Some(name);
        is_it || n.kids.iter().any(|k| changes(k, name))
    }
    let is_place = |n: &Node| matches!(n.kind, Kind::Var | Kind::Field);
    let is_lent = |k: &Node| k.kind == Kind::Ref && k.val == "&mut" && is_place(&k.kids[0]);
    if items.kind != Kind::ArrayLit || items.kids.is_empty() || leaves(body) {
        return None;
    }
    let are_lent = items.kids.iter().all(is_lent);
    if !are_lent && !(items.kids.iter().all(is_place) && changes(body, name)) {
        return None;
    }
    let span = items.span;
    // `{ .. }` for its own sake
    let alone = |body: Node| {
        let any = Node::new(Kind::Pattern, "_", vec![]).at(span);
        let arm = Node::new(Kind::Arm, "", vec![any, body]).at(span);
        let value = Node::new(Kind::Int, "0", vec![]).at(span);
        Node::new(Kind::Match, "", vec![value, arm]).at(span)
    };
    let each = items.kids.iter().map(|k| {
        let place = match k.kind {
            Kind::Ref => k.clone(),
            _ => Node::new(Kind::Ref, "&mut", vec![k.clone()]).at(k.span),
        };
        let unknown = Node::new(Kind::Type, "_", vec![]).at(span);
        let own = Node::new(Kind::Let, name, vec![unknown, place]).at(span);
        let mut body = body.clone();
        body.kids.insert(0, own);
        alone(body)
    });
    Some(alone(Node::new(Kind::Block, "", each.collect()).at(span)))
}

/// `for c in map.values()` where something in `c` can change although it is only lent: the
/// values where they are, and not a list of copies.
pub(super) fn values_in_loop(names: String, mut items: Node) -> (String, Node) {
    let is_values = items.kind == Kind::Call && items.val == ".values" && items.kids.len() == 1;
    if !is_values || names::parts(&names).is_none() && names.contains(',') {
        return (names, items);
    }
    let map = place_of(items.kids.remove(0));
    let items = match is_place(&map) {
        true => {
            let span = map.span;
            Node::new(Kind::Ref, "&", vec![map]).at(span)
        }
        false => map,
    };
    (format!("(_, {names})"), items)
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
    if of(&items, ".enumerate") && matches!(&*items.kids[0].val, ".iter_mut" | ".values_mut") {
        let all = &items.kids[0];
        let parts = names::parts(&names);
        let names = match (parts.as_deref(), &*all.val) {
            (Some([i, value]), ".values_mut") => format!("({i}, (_, {value}))"),
            _ if of(all, ".iter_mut") => names,
            _ => return (names, items),
        };
        let list = lent(place_of(all.kids[0].clone()));
        return (names, call(".enumerate", vec![list]).at(items.span));
    }
    (names, items)
}
