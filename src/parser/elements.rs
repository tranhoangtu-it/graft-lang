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

/// What to write where the elements would have to be kept or handed on.
pub(crate) const ONLY_THERE: &str = "what `iter_mut` gives can be changed in a loop, `for x in list.iter_mut().filter(..)`, or be one element that `find`, `next`, `min_by_key` or `max_by_key` looks for; a list of such places cannot be made, but one of positions can";

/// The list and the positions, if `n` is a chain of elements that can be changed.
fn chain(n: &Node) -> Option<(&Node, Node)> {
    if n.kind != Kind::Call || n.val != CHAIN {
        return None;
    }
    let list = n.kids.first().filter(|l| is_place(l))?;
    let all = || {
        let int = Node::new(Kind::Int, "0", vec![]).at(n.span);
        let end = call("len", vec![list.clone()]).at(n.span);
        Node::new(Kind::Range, "a..b", vec![int, end]).at(n.span)
    };
    Some((list, n.kids.get(1).cloned().unwrap_or_else(all)))
}

/// `let names = &list[at];`, or with `&mut`.
fn named(names: &str, list: &Node, how: &str) -> Node {
    let span = list.span;
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let at = new(Kind::Var, "at", vec![]);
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
fn names_for(names: &str, list: &Node, how: &str, is_counted: bool) -> Option<Vec<Node>> {
    let mut names = names::variable(names).0;
    let mut stmts = Vec::new();
    let parts = names::parts(names);
    if is_counted {
        let [i, x] = parts.as_deref()? else {
            return None;
        };
        if *i != "_" {
            let unknown = Node::new(Kind::Type, "_", vec![]).at(list.span);
            let at = Node::new(Kind::Var, "at", vec![]).at(list.span);
            stmts.push(Node::new(Kind::Let, *i, vec![unknown, at]).at(list.span));
        }
        names = x;
    }
    if names != "_" {
        stmts.push(named(names, list, how));
    }
    Some(stmts)
}

/// The function for an element as one for its position.
fn by_position(f: Node, list: &Node, how: &str, is_counted: bool) -> Node {
    let span = f.span;
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let mut stmts = Vec::new();
    if f.kind == Kind::Lambda && f.kids.len() == 2 {
        let mut kids = f.kids.into_iter();
        if let (Some(name), Some(body)) = (kids.next(), kids.next()) {
            stmts.extend(names_for(&name.val, list, how, is_counted).unwrap_or_default());
            stmts.extend(body.kids);
        }
    } else {
        let at = new(Kind::Var, "at", vec![]);
        let element = new(Kind::Index, "", vec![list.clone(), at]);
        stmts.push(new(
            Kind::Call,
            &f.val,
            vec![new(Kind::Ref, "&", vec![element])],
        ));
    }
    let body = new(Kind::Block, "", stmts);
    new(Kind::Lambda, "", vec![new(Kind::Bind, "at", vec![]), body])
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
    let is_whole = args[0].kids.len() == 1;
    if is_counted && !matches!(name, "filter" | "skip" | "take" | "rev" | "step_by") {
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
        vec![by_position(f, &list, "&", is_counted)]
    };
    // The elements themselves are what is compared.
    let copies = || {
        let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids);
        let at = new(Kind::Var, "at", vec![]);
        let element = new(Kind::Index, "", vec![list.clone(), at]);
        let copy = call("clone", vec![new(Kind::Ref, "&", vec![element])]);
        let body = new(Kind::Block, "", vec![copy]);
        vec![new(
            Kind::Lambda,
            "",
            vec![new(Kind::Bind, "at", vec![]), body],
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
            let change = by_position(more.swap_remove(0), &list, "&mut", is_counted);
            on_positions(".for_each", vec![change])
        }
        ("find", 1) if !is_whole => lends(on_positions(".find", by(more))),
        ("next", 0) if !is_whole => lends(on_positions(".first", more)),
        ("last", 0) if !is_whole => lends(on_positions(".last", more)),
        ("nth", 1) if !is_whole => lends(on_positions(".get", more)),
        ("count", 0) => on_positions(".len", more),
        ("any" | "all", 1) => on_positions(&format!(".{name}"), by(more)),
        _ => {
            args.extend(more);
            return Err(args);
        }
    })
}

/// The names of a loop, what it goes through, and what stands at the start of its body.
pub(super) type InLoop = (String, Node, Vec<Node>);

/// A loop over such a chain: over the positions, with a name for the place at each. `Err` with
/// both when it is none.
pub(super) fn in_loop(names: String, items: Node) -> Result<InLoop, (String, Node)> {
    // `for (x, y) in xs.iter_mut().zip(ys)`
    let is_beside = items.kind == Kind::Call && items.val == ".zip" && items.kids.len() == 2;
    if let Some((list, positions)) = items.kids.first().filter(|_| is_beside).and_then(chain) {
        if let Some([x, y]) = names::parts(&names).as_deref() {
            let both = call(".zip", vec![positions, items.kids[1].clone()]).at(items.span);
            let place = named(x, list, "&mut");
            return Ok((format!("(at, {y})"), both, vec![place]));
        }
        return Err((names, items));
    }
    // `for (key, value) in map.range_mut(from..)`
    if items.kind == Kind::Call && items.val == ".range_mut" && items.kids.len() == 2 {
        if !is_place(&items.kids[0]) {
            return Err((names, items));
        }
        let found = names_for(&names, &items.kids[0], "&mut", true);
        return match found {
            Some(stmts) => {
                let range = super::habits::method("range", items.kids, &[]);
                Ok(("(at, _)".to_string(), range.at(items.span), stmts))
            }
            None => Err((names, items)),
        };
    }
    // Counted before some were left out.
    if items.kind == Kind::Call && items.val == CHAIN && items.kids.len() == 3 {
        let found = chain(&items).and_then(|(list, positions)| {
            let stmts = names_for(&names, list, "&mut", true)?;
            Some(("at".to_string(), positions, stmts))
        });
        return found.ok_or((names, items));
    }
    let is_counted = items.kind == Kind::Call && items.val == ".enumerate" && items.kids.len() == 1;
    let of = match is_counted {
        true => &items.kids[0],
        false => &items,
    };
    let Some((list, positions)) = chain(of).filter(|_| of.kids.len() == 2) else {
        return Err((names, items));
    };
    if !is_counted {
        let place = named(&names, list, "&mut");
        return Ok(("at".to_string(), positions, vec![place]));
    }
    match names::parts(&names).as_deref() {
        Some([i, x]) => {
            let place = named(x, list, "&mut");
            Ok((format!("{i}, at"), positions, vec![place]))
        }
        _ => Err((names, items)),
    }
}
