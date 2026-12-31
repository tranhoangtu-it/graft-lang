//! `list.iter_mut().filter(..).min_by_key(..)`: elements that are looked for and then changed
//! where they are. A list gives copies of its elements to a function, so what is looked for is
//! their positions, and in the end the place at the one that was found is lent.
//!
//! In the tree such a chain is a call of `.iter_mut` with the list and the positions that are
//! left, until something is done with the elements.

use crate::ast::{Kind, Node};
use crate::names;

use super::habits::{call, is_place};

const CHAIN: &str = ".iter_mut";
const POSITIONS: &str = ".element_positions";

/// What to say of a map, which has no such positions.
pub(crate) const BY_KEYS: &str = "the entries of a map that change are found by their keys and not by their positions; go through all of them, `for (key, value) in map.iter_mut() { if .. { .. } }`, or look for the key and use `map.get_mut(&key)`";

/// What to write where the elements would have to be kept or handed on.
pub(crate) const ONLY_THERE: &str = "what `iter_mut` gives can be changed in a loop, `for x in list.iter_mut().filter(..)`, or be one element that `find`, `next`, `min_by_key` or `max_by_key` looks for; a list of such places cannot be made, but one of positions can";

/// The list and the positions, if `n` is a chain of elements that can be changed.
fn chain(n: &Node) -> Option<(&Node, Node)> {
    if n.kind != Kind::Call || n.val != CHAIN {
        return None;
    }
    let list = n.kids.first().filter(|l| is_place(l))?;
    if super::changes::is_part(list) {
        // They are counted from the start of the part.
        let ends = super::changes::ends_of(list.kids[1].clone(), &list.kids[0]);
        let all = || Node::new(Kind::Range, "a..b", ends.to_vec()).at(n.span);
        let positions = n.kids.get(1).cloned().unwrap_or_else(all);
        return (n.kids.len() < 3).then_some((&list.kids[0], positions));
    }
    let all = || {
        let int = Node::new(Kind::Int, "0", vec![]).at(n.span);
        let end = call("len", vec![list.clone()]).at(n.span);
        Node::new(Kind::Range, "a..b", vec![int, end]).at(n.span)
    };
    Some((list, n.kids.get(1).cloned().unwrap_or_else(all)))
}

/// Whether a variable of this name from around `n` is used in there.
fn uses(n: &Node, name: &str) -> bool {
    let is_bound = |n: &Node| {
        let binds = n.kids.split_last().map_or(&[][..], |(_, binds)| binds);
        n.kind == Kind::Lambda && binds.iter().any(|b| b.val == name)
    };
    let is_it = |val: &str| val.split('.').next() == Some(name);
    matches!(n.kind, Kind::Var | Kind::Assign | Kind::Call) && is_it(&n.val)
        || !is_bound(n) && n.kids.iter().any(|k| uses(k, name))
}

/// A name for a position that none of the nodes uses for something else.
fn free_name<'n>(nodes: impl Iterator<Item = &'n Node> + Clone) -> String {
    let is_free = |name: &String| !nodes.clone().any(|n| uses(n, name));
    let others = (2..).map(|i| format!("at_{i}"));
    let mut all = std::iter::once("at".to_string()).chain(others);
    all.find(is_free).unwrap_or_default()
}

/// `let names = &list[at];`, or with `&mut`.
fn named(names: &str, list: &Node, how: &str, at: &str) -> Node {
    let span = list.span;
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let at = new(Kind::Var, at, vec![]);
    let element = new(Kind::Index, "", vec![list.clone(), at]);
    let kind = match names::parts(names).is_some() {
        true => Kind::LetTuple,
        false => Kind::Let,
    };
    let unknown = new(Kind::Type, "_", vec![]);
    new(
        kind,
        names,
        vec![unknown, new(Kind::Ref, how, vec![element])],
    )
}

/// Names for the element at a position, and for the position itself where it is counted.
fn names_for(names: &str, list: &Node, how: &str, is_counted: bool, at: &str) -> Option<Vec<Node>> {
    let mut names = names::variable(names).0;
    let mut stmts = Vec::new();
    let parts = names::parts(names);
    if is_counted {
        let [i, x] = parts.as_deref()? else {
            return None;
        };
        if *i != "_" {
            let unknown = Node::new(Kind::Type, "_", vec![]).at(list.span);
            let at = Node::new(Kind::Var, at, vec![]).at(list.span);
            stmts.push(Node::new(Kind::Let, *i, vec![unknown, at]).at(list.span));
        }
        names = x;
    }
    if names != "_" {
        stmts.push(named(names, list, how, at));
    }
    Some(stmts)
}

/// The function for an element as one for its position.
fn by_position(f: Node, list: &Node, how: &str, is_counted: bool, at: &str) -> Node {
    let span = f.span;
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let mut stmts = Vec::new();
    if f.kind == Kind::Lambda && f.kids.len() == 2 {
        let mut kids = f.kids.into_iter();
        if let (Some(name), Some(body)) = (kids.next(), kids.next()) {
            stmts.extend(names_for(&name.val, list, how, is_counted, at).unwrap_or_default());
            stmts.extend(body.kids);
        }
    } else {
        let at = new(Kind::Var, at, vec![]);
        let element = new(Kind::Index, "", vec![list.clone(), at]);
        stmts.push(new(
            Kind::Call,
            &f.val,
            vec![new(Kind::Ref, "&", vec![element])],
        ));
    }
    let body = new(Kind::Block, "", stmts);
    new(Kind::Lambda, "", vec![new(Kind::Bind, at, vec![]), body])
}

/// What `.name(args)` does to such a chain, which is the first of `args`. `Err` with them when
/// it is none, or when this cannot be done.
pub(super) fn method(name: &str, mut args: Vec<Node>) -> Result<Node, Vec<Node>> {
    // `.iter_mut().enumerate().filter(|(i, x)| ..)` counts all elements, so by their positions.
    let is_counted = args.first().is_some_and(|a| {
        let is_all = |k: &Node| k.val == CHAIN && k.kids.len() == 1;
        a.kind == Kind::Call && a.val == ".enumerate" && a.kids.len() == 1 && is_all(&a.kids[0])
            || a.kind == Kind::Call && a.val == CHAIN && a.kids.len() == 3
    });
    let of = match args.first() {
        Some(a) if a.val == ".enumerate" && is_counted => a.kids.first(),
        first => first,
    };
    let Some((list, positions)) = of.and_then(chain) else {
        return Err(args);
    };
    let list = list.clone();
    let at = free_name(args.iter());
    let is_whole = args[0].kids.len() == 1;
    let keeps_count = matches!(
        name,
        "filter" | "skip" | "take" | "rev" | "step_by" | "try_for_each"
    );
    if is_counted && !keeps_count {
        return Err(args);
    }
    let on_positions = |function: &str, more: Vec<Node>| {
        let all = std::iter::once(positions.clone()).chain(more);
        call(function, all.collect())
    };
    let still = |positions: Node| {
        let mark = is_counted.then(|| Node::new(Kind::Bool, "true", vec![]).at(positions.span));
        let all = [list.clone(), positions].into_iter().chain(mark);
        call(CHAIN, all.collect())
    };
    // The place at the position that was found, if one was.
    let lends = |found: Node| call(".place_at", vec![list.clone(), found]);
    let more = args.split_off(1);
    let by = |mut more: Vec<Node>| {
        let f = more.swap_remove(0);
        vec![by_position(f, &list, "&", is_counted, &at)]
    };
    // The elements themselves are what is compared.
    let copies = || {
        let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids);
        let var = new(Kind::Var, &at, vec![]);
        let element = new(Kind::Index, "", vec![list.clone(), var]);
        let copy = call("clone", vec![new(Kind::Ref, "&", vec![element])]);
        let body = new(Kind::Block, "", vec![copy]);
        vec![new(
            Kind::Lambda,
            "",
            vec![new(Kind::Bind, &at, vec![]), body],
        )]
    };
    Ok(match (name, more.len()) {
        ("filter" | "skip_while" | "take_while", 1) => {
            still(on_positions(&format!(".{name}"), by(more)))
        }
        ("skip" | "take" | "step_by", 1) => still(on_positions(&format!(".{name}"), more)),
        ("rev", 0) => still(on_positions(".rev", more)),
        ("by_ref", 0) => still(positions),
        ("min_by_key" | "least_by_key", 1) => lends(on_positions(".least_by_key", by(more))),
        ("max_by_key" | "greatest_by_key", 1) => lends(on_positions(".greatest_by_key", by(more))),
        ("min" | "least", 0) => lends(on_positions(".least_by_key", copies())),
        ("max" | "greatest", 0) => lends(on_positions(".greatest_by_key", copies())),
        ("for_each", 1) if !is_whole => {
            let mut more = more;
            let change = by_position(more.swap_remove(0), &list, "&mut", is_counted, &at);
            on_positions(".for_each", vec![change])
        }
        ("try_for_each", 1) => {
            let mut more = more;
            let change = by_position(more.swap_remove(0), &list, "&mut", is_counted, &at);
            on_positions(".try_for_each", vec![change])
        }
        ("find", 1) if !is_whole => lends(on_positions(".find", by(more))),
        ("next", 0) if !is_whole => lends(on_positions(".first", more)),
        ("last", 0) if !is_whole => lends(on_positions(".last", more)),
        ("nth", 1) if !is_whole => lends(on_positions(".get", more)),
        // Which ones they are does not matter then, so those of a map can be counted too.
        ("count", 0) => {
            let mut all = on_positions(".len", more);
            if !super::habits::has_function(&all) {
                by_length(&mut all, &list);
            }
            all
        }
        ("any" | "all", 1) => on_positions(&format!(".{name}"), by(more)),
        _ => {
            args.extend(more);
            return Err(args);
        }
    })
}

/// The names of a loop, what it goes through, and what stands at the start of its body.
pub(super) type InLoop = (String, Node, Vec<Node>);

/// `for part in list.chunks_mut(size)`: over how many there are, with a name for each part.
fn by_chunks(names: &str, items: &Node, body: Option<&Node>) -> Option<InLoop> {
    let is_counted = items.kind == Kind::Call && items.val == ".enumerate" && items.kids.len() == 1;
    let of = if is_counted { &items.kids[0] } else { items };
    let is_exact = of.val == ".chunks_exact_mut";
    let (Kind::Call, [list, size]) = (of.kind, of.kids.as_slice()) else {
        return None;
    };
    // The size is looked at for every part.
    let is_steady = matches!(size.kind, Kind::Int | Kind::Var | Kind::Field);
    if !(is_exact || of.val == ".chunks_mut") || !is_place(list) || !is_steady {
        return None;
    }
    let parts = names::parts(names);
    let (i, part) = match (is_counted, parts.as_deref()) {
        (true, Some([i, part])) => (Some(*i).filter(|i| *i != "_"), *part),
        (false, None) => (None, names),
        _ => return None,
    };
    let at = match i {
        Some(i) => i.to_string(),
        None => free_name([items].into_iter().chain(body)),
    };
    let span = items.span;
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let int = |n: &str| new(Kind::Int, n, vec![]);
    let bin = |op: &str, a: Node, b: Node| new(Kind::Binary, op, vec![a, b]);
    let len = || call("len", vec![list.clone()]).at(span);
    let rounded = match is_exact {
        true => len(),
        false => bin("-", bin("+", len(), size.clone()), int("1")),
    };
    let count = bin("/", rounded, size.clone());
    let position = || new(Kind::Var, &at, vec![]);
    let from = bin("*", position(), size.clone());
    let to = bin("*", bin("+", position(), int("1")), size.clone());
    let to = match is_exact {
        true => to,
        false => call("min", vec![to, len()]).at(span),
    };
    let range = new(Kind::Range, "a..b", vec![from, to]);
    let lent = new(
        Kind::Ref,
        "&mut",
        vec![new(Kind::Index, "", vec![list.clone(), range])],
    );
    let unknown = new(Kind::Type, "_", vec![]);
    let place = new(Kind::Let, part, vec![unknown, lent]);
    let all = new(Kind::Range, "a..b", vec![int("0"), count]);
    let stmts = if part == "_" { Vec::new() } else { vec![place] };
    Some((at, all, stmts))
}

/// The list whose elements a call is about to look for, if `args` are those of such a call.
pub(super) fn list_of(args: &[Node]) -> Option<Node> {
    let first = args.first()?;
    let of = match first.val == ".enumerate" {
        true => first.kids.first()?,
        false => first,
    };
    let is_all = of.kind == Kind::Call && of.val == CHAIN && of.kids.len() == 1;
    is_all.then(|| of.kids[0].clone())
}

/// `list.iter_mut().nth(i)` as one that looks for a position, or it would become `get_mut(i)`,
/// which takes a key where the list is a map.
pub(super) fn by_position_alone(name: &str, args: &mut [Node], list: &Node) {
    if let ("nth", Some(all)) = (name, args.first_mut().filter(|a| a.val == CHAIN)) {
        let positions = call(POSITIONS, vec![list.clone()]).at(all.span);
        all.kids.push(positions);
    }
}

/// The positions that `of_list` asked for by name, counted from 0 again.
fn by_length(n: &mut Node, list: &Node) {
    if n.kind == Kind::Call && n.val == POSITIONS && n.kids[0].same_tree(list) {
        let int = Node::new(Kind::Int, "0", vec![]).at(n.span);
        let end = call("len", vec![list.clone()]).at(n.span);
        *n = Node::new(Kind::Range, "a..b", vec![int, end]).at(n.span);
    }
    n.kids.iter_mut().for_each(|k| by_length(k, list));
}

/// Asks for the positions in `n` by name where a program has maps. The entries of a map are found
/// by their keys, which can be numbers as well, and `.element_positions()` is there for lists
/// alone, so that the checker sees what this is.
pub(super) fn of_list(n: &mut Node, list: &Node) {
    let is_all = n.kind == Kind::Range
        && matches!(n.kids.as_slice(), [_, end] if end.val == "len" && end.kids[0].same_tree(list));
    if is_all {
        *n = call(POSITIONS, vec![list.clone()]).at(n.span);
    } else if n.kind == Kind::Call {
        // Those of a chain stand after the list.
        let at = usize::from(n.val == CHAIN && n.kids.len() > 1);
        n.kids
            .get_mut(at)
            .into_iter()
            .for_each(|k| of_list(k, list));
    }
}

/// A loop over such a chain: over the positions, with a name for the place at each. The `body`
/// may need the usual name of a position for something else.
pub(super) fn in_loop(names: &str, items: &Node, body: Option<&Node>) -> Option<InLoop> {
    if let Some(parts) = by_chunks(names, items, body) {
        return Some(parts);
    }
    let at = free_name([items].into_iter().chain(body));
    // `for (x, y) in xs.iter_mut().zip(ys)`
    let is_beside = items.kind == Kind::Call && items.val == ".zip" && items.kids.len() == 2;
    if let Some((list, positions)) = items.kids.first().filter(|_| is_beside).and_then(chain) {
        if let Some([x, y]) = names::parts(names).as_deref() {
            let both = call(".zip", vec![positions, items.kids[1].clone()]).at(items.span);
            let place = named(x, list, "&mut", &at);
            return Some((format!("({at}, {y})"), both, vec![place]));
        }
        return None;
    }
    // `for (key, value) in map.range_mut(from..)`
    if items.kind == Kind::Call && items.val == ".range_mut" && items.kids.len() == 2 {
        if !is_place(&items.kids[0]) {
            return None;
        }
        let stmts = names_for(names, &items.kids[0], "&mut", true, &at)?;
        let range = super::habits::method("range", items.kids.clone(), &[]);
        return Some((format!("({at}, _)"), range.at(items.span), stmts));
    }
    // Counted before some were left out.
    if items.kind == Kind::Call && items.val == CHAIN && items.kids.len() == 3 {
        let (list, positions) = chain(items)?;
        let stmts = names_for(names, list, "&mut", true, &at)?;
        return Some((at, positions, stmts));
    }
    let is_counted = items.kind == Kind::Call && items.val == ".enumerate" && items.kids.len() == 1;
    let of = match is_counted {
        true => &items.kids[0],
        false => items,
    };
    let (list, positions) = chain(of).filter(|_| of.kids.len() == 2)?;
    if !is_counted {
        let place = named(names, list, "&mut", &at);
        return Some((at, positions, vec![place]));
    }
    match names::parts(names).as_deref() {
        Some([i, x]) => {
            let place = named(x, list, "&mut", &at);
            Some((format!("{i}, {at}"), positions, vec![place]))
        }
        _ => None,
    }
}
