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

use crate::ast::{ends_of, gives_nothing, is_empty_part, is_static, is_value, Kind, Node, LAST};
use crate::names;
use crate::template;
use crate::types::is_tuple;

use super::{changes, habits, scopes, targets};

#[derive(Clone, Copy, PartialEq)]
enum Tail {
    Nobody,
    Value,
    Return,
}

/// Gives an item that was put together from pieces the one form it has in the tree.
pub fn settle(item: &mut Node) {
    settle_beside(item, &super::Beside::default());
}

/// The same for an item beside others that say how it is read.
pub fn settle_beside(item: &mut Node, beside: &super::Beside) {
    settle_effects(item);
    settle_blocks(item);
    if super::statics::settle_kind(item) {
        settle_blocks(item);
    }
    // A star can stand for what a `deref` of the program gives.
    if item.kind == Kind::Fn && !beside.leads {
        super::handles::settle_stars(item);
    }
}

/// The function a program starts with may print without saying so. One called `main` in a module
/// is a function like any other.
pub(super) fn settle_effects(item: &mut Node) {
    if item.kind == Kind::Fn && item.val == "main" {
        item.kids[2].kids.retain(|e| e.val != "io");
    }
}

/// Gives every block of an item the one form its last expression has in the tree.
pub(super) fn settle_blocks(item: &mut Node) {
    match item.kind {
        Kind::Fn => {
            if is_static(item) && settle_value(&mut item.kids[3]) {
                return;
            }
            let shares = has_targets(&item.kids[3]) && super::handles::has_handles(item);
            let body = &mut item.kids[3];
            if has_targets(body) {
                scopes::told_apart(body);
                looked_at_through(body);
                let cursors = cursors(body, shares);
                if cursors.iter().any(|(_, how)| how == "&mut") {
                    let is_one =
                        |name: &str| cursors.iter().any(|(n, how)| n == name && how == "&mut");
                    targets::tuples_of_targets(body, &is_one);
                }
                copy_kept(body, &cursors);
                scopes::together(body);
            } else {
                copy_kept(body, &[]);
            }
            let returns = !gives_nothing(item);
            let tail = if returns { Tail::Return } else { Tail::Nobody };
            block(&mut item.kids[3], tail);
        }
        Kind::Const => {
            if let Some(value) = item.kids.pop() {
                item.kids.push(habits::looked_at(value));
            }
            copy_kept(&mut item.kids[1], &[]);
            expr(&mut item.kids[1]);
        }
        _ => {}
    }
}

/// The body of a `static` that is one value stays that, also if it is an `if`. False when
/// there is more in it.
fn settle_value(body: &mut Node) -> bool {
    let is_one = |s: &Node| {
        let is_choice = matches!(s.kind, Kind::If | Kind::Match);
        s.kind == Kind::Return && s.kids.len() == 1 || is_choice || is_value(s)
    };
    let has_no_comments = body.end_comments.is_empty();
    let is_value =
        has_no_comments && matches!(&body.kids[..], [s] if s.comments.is_empty() && is_one(s));
    let Some(mut value) = is_value.then(|| body.kids.pop()).flatten() else {
        return false;
    };
    if value.kind == Kind::Return {
        value = value.kids.swap_remove(0);
    }
    let mut value = habits::looked_at(value);
    copy_kept(&mut value, &[]);
    expr(&mut value);
    let span = value.span;
    body.kids
        .push(Node::new(Kind::Return, "", vec![value]).at(span));
    true
}

/// How a value is a place that is lent, itself or in the ways through an `if` or a `match`.
fn lends(n: &Node) -> Option<&str> {
    match n.kind {
        Kind::Ref => Some(&n.val),
        Kind::If | Kind::Match => n.kids[1..].iter().find_map(lends),
        Kind::Arm | Kind::Block => n.kids.last().and_then(lends),
        _ => None,
    }
}

/// Whether a variable gets a place that is lent, so that it may be one of those that `cursors`
/// finds.
fn has_targets(n: &Node) -> bool {
    matches!(n.kind, Kind::LetMut | Kind::Assign) && n.kids.last().and_then(lends).is_some()
        || n.kids.iter().any(has_targets)
}

/// `&list[1..]`, a part of what a variable has, or an `if` or a `match` that gives one: each way
/// through it ends in a part or in all of what a variable has.
fn is_part_of_variable(n: &Node) -> bool {
    let mut ends = Vec::new();
    ends_of(n, &mut ends);
    ends.retain(|end| !never_ends(end));
    let is_place = |end: &Node| habits::is_place(end) || end.kind == Kind::Ref && end.val == "&";
    let fits = |end: &&Node| is_part_itself(end) || is_place(end) && !targets::is_made(end);
    ends.iter().any(|end| is_part_itself(end)) && ends.iter().all(fits)
}

/// Whether a way through an `if` or a `match` that ends in this leaves, so that it has no value.
fn never_ends(end: &Node) -> bool {
    let leaves = ["panic", "unreachable", "todo", "unimplemented", "exit"];
    matches!(end.kind, Kind::Return | Kind::Break | Kind::Continue)
        || end.kind == Kind::Call && leaves.contains(&&*end.val)
}

/// `&list[1..]`
fn is_part_itself(n: &Node) -> bool {
    fn is_of_variable(n: &Node) -> bool {
        match n.kind {
            Kind::Var => true,
            Kind::Field => is_of_variable(&n.kids[0]),
            Kind::Index => !changes::is_part(n) && is_of_variable(&n.kids[0]),
            _ => false,
        }
    }
    if is_empty_part(n) {
        return true;
    }
    let place = n
        .kids
        .first()
        .filter(|_| n.kind == Kind::Ref && n.val == "&");
    place.is_some_and(|p| changes::is_part(p) && is_of_variable(&p.kids[0]))
}

/// `let mut v = clone(v);`, with which a function begins whose parameter gets another target,
/// as `let mut v = &v;` if that is a part of a list or a text later.
fn looked_at_through(body: &mut Node) {
    fn in_lambdas(n: &mut Node) {
        match n.kids.last_mut().filter(|_| n.kind == Kind::Lambda) {
            Some(body) => looked_at_through(body),
            None => n.kids.iter_mut().for_each(in_lambdas),
        }
    }
    body.kids.iter_mut().for_each(in_lambdas);
    fn gets_part(n: &Node, name: &str) -> bool {
        n.kind == Kind::Assign && n.val == name && is_part_of_variable(&n.kids[0])
            || n.kids.iter().any(|k| gets_part(k, name))
    }
    let is_own = |s: &Node| {
        let copy = s
            .kids
            .get(1)
            .filter(|c| s.kind == Kind::LetMut && c.val == "clone");
        let of = copy.and_then(|c| c.kids.first());
        of.is_some_and(|of| {
            let name = s.val.split(scopes::APART).next();
            of.kind == Kind::Var && name == Some(&*of.val) && gets_part(body, &s.val)
        })
    };
    let own: Vec<usize> = (0..body.kids.len())
        .filter(|i| is_own(&body.kids[*i]))
        .collect();
    for i in own {
        let copy = &mut body.kids[i].kids[1];
        (copy.kind, copy.val) = (Kind::Ref, "&".into());
    }
}

/// The variables that stand for one place after the other, and how: `let mut at = &list;`
/// and later `at = &node.next;`. One that is only looked at and gets something made on the
/// spot as well, `text = text.trim();`, or that changes places with another, has a copy. A part
/// of a list or of a text, `rest = &rest[1..];`, is not one of these: what is shared in it is
/// counted, so somebody could tell a copy from it. Only a part of a list that is made after the
/// variable is copied, but not in a function that `shares` something: it is refused there.
fn cursors(body: &Node, shares: bool) -> Vec<(String, String)> {
    #[derive(Default)]
    struct Found<'n> {
        declared: Vec<&'n str>,
        moved: Vec<(&'n str, &'n str)>,
        copies: Vec<&'n str>,
        /// Those that get a part of a list or of a text.
        parts: Vec<&'n str>,
        /// What gets the value of which other variable.
        of: Vec<(&'n str, &'n str)>,
        /// The names of what a call gave or of something in it, each with how many of the
        /// variables above there were by then.
        made: Vec<(&'n str, usize)>,
        /// The same for variables that can change.
        made_to_change: Vec<(&'n str, usize)>,
    }
    fn named<'n>(value: &'n Node, found: &mut Vec<&'n str>) {
        match value.kind {
            Kind::Var => found.push(value.val.split('.').next().unwrap_or(&value.val)),
            Kind::Ref | Kind::Field | Kind::Index => named(&value.kids[0], found),
            Kind::If | Kind::Match => value.kids[1..].iter().for_each(|way| named(way, found)),
            Kind::Arm | Kind::Block => value.kids.last().into_iter().for_each(|v| named(v, found)),
            _ => {}
        }
    }
    fn collect<'n>(n: &'n Node, found: &mut Found<'n>) {
        let value = n.kids.last();
        let name = n.val.as_str();
        if let (Kind::LetMut | Kind::Assign, Some(value)) = (n.kind, value) {
            if is_part_of_variable(value) {
                found.parts.push(name);
            } else if targets::is_made(value) {
                found.copies.push(name);
            }
        }
        // A lambda cannot leave a part behind for the variable of the function around it.
        if n.kind == Kind::Lambda {
            let (mut own, mut assigned) = (Vec::new(), Vec::new());
            assigned_in(n, &mut own, &mut assigned);
            assigned.retain(|name| !own.contains(name));
            found.copies.extend(assigned);
        }
        if let (Kind::LetMut | Kind::Assign, Some(value)) = (n.kind, value) {
            let mut names = Vec::new();
            named(value, &mut names);
            found.of.extend(names.into_iter().map(|of| (name, of)));
        }
        let gives = |at: usize| n.kids.get(at).is_some_and(targets::is_made);
        let bound: Vec<&str> = match n.kind {
            Kind::Match if gives(0) => {
                let patterns = n.kids[1..].iter().flat_map(crate::ast::patterns);
                let bound = patterns.flat_map(crate::ast::binding);
                bound.flat_map(|b| names::all(&b.val)).collect()
            }
            Kind::ForEach if gives(0) => {
                let (first, second) = names::of_loop(&n.val);
                first.into_iter().chain(names::all(second)).collect()
            }
            Kind::Let | Kind::LetTuple if gives(1) => names::all(name).collect(),
            _ => Vec::new(),
        };
        let count = found.declared.len();
        if n.kind == Kind::LetMut && gives(1) {
            found.made_to_change.push((name, count));
        }
        found.made.extend(bound.into_iter().map(|b| (b, count)));
        match n.kind {
            Kind::LetMut if value.is_some_and(|v| habits::is_place(v) || lends(v).is_some()) => {
                found.declared.push(name);
                // Without a `*` before its name it never stands for what is there.
                let is_one = value.is_some_and(|v| v.kind == Kind::Ref && v.val == "&mut");
                found.moved.extend(is_one.then_some((name, "&mut")));
            }
            Kind::Assign => (found.moved).extend(value.and_then(lends).map(|how| (name, how))),
            Kind::AssignTuple => found.copies.extend(n.kids.iter().map(|k| k.val.as_str())),
            // `std::mem::swap(&mut a, &mut b)`
            Kind::Ref if n.val == "&mut" && n.kids[0].kind == Kind::Var => {
                found.copies.push(&n.kids[0].val);
            }
            _ => {}
        }
        n.kids.iter().for_each(|k| collect(k, found));
    }
    fn assigned_in<'n>(n: &'n Node, own: &mut Vec<&'n str>, names: &mut Vec<&'n str>) {
        match n.kind {
            Kind::LetMut => own.push(&n.val),
            Kind::Assign if is_part_of_variable(&n.kids[0]) => names.push(&n.val),
            _ => {}
        }
        n.kids.iter().for_each(|k| assigned_in(k, own, names));
    }
    let mut found = Found::default();
    collect(body, &mut found);
    let Found {
        declared,
        mut moved,
        mut copies,
        parts,
        of,
        made,
        made_to_change,
    } = found;
    // What was there before the variable outlives it.
    let gets_made = of.iter().filter(|(name, from)| {
        let at = declared.iter().position(|d| d == name);
        let is_later = |made: &[(&str, usize)], at: usize| {
            made.iter().any(|(m, count)| m == from && *count > at)
        };
        let is_copied = !shares && parts.contains(name);
        at.is_some_and(|at| is_later(&made, at) || is_copied && is_later(&made_to_change, at))
    });
    copies.extend(gets_made.map(|(name, _)| *name));
    // Nor can one stand for the place of another that has a copy, or for one in a part that the
    // other gives up for the next.
    let is_copy = |name: &str, copies: &[&str]| {
        copies.contains(&name) && moved.iter().any(|(m, how)| *m == name && *how == "&")
    };
    let is_given_up = |name: &str, from: &str| parts.contains(&from) && !parts.contains(&name);
    while let Some((name, _)) = of.iter().find(|(name, from)| {
        !copies.contains(name) && (is_copy(from, &copies) || is_given_up(name, from))
    }) {
        copies.push(name);
    }
    moved.retain(|(name, how)| {
        declared.contains(name) && (*how == "&mut" || !copies.contains(name))
    });
    let own = |(name, how): (&str, &str)| (name.to_string(), how.to_string());
    moved.into_iter().map(own).collect()
}

/// What a variable or a place gets is its own: `&x` there is a copy, unless the variable is
/// one that stands for other places.
fn copy_kept(n: &mut Node, cursors: &[(String, String)]) {
    let how = match n.kind {
        Kind::LetMut | Kind::Assign => cursors.iter().find(|(name, _)| *name == n.val),
        _ => None,
    };
    let gets = matches!(
        n.kind,
        Kind::LetMut | Kind::Assign | Kind::AssignIndex | Kind::AssignTuple
    );
    if let Some(value) = gets.then(|| n.kids.pop()).flatten() {
        let is_lent = value.kind == Kind::Ref && value.val == "&";
        n.kids.push(match how {
            Some((_, how)) => targets::as_places(value, how),
            None => habits::copied(value),
        });
        // `let mut parts: &[i64] = &list;`
        if let (true, None, Kind::LetMut, Some(ty)) = (is_lent, how, n.kind, n.kids[0].ty.get()) {
            let kept = habits::kept(ty);
            n.kids[0].val = kept.name();
            n.kids[0].ty.set(kept);
        }
    }
    n.kids.iter_mut().for_each(|k| copy_kept(k, cursors));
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
        if s.kind == Kind::ExprStmt && s.val == LAST {
            match last && tail != Tail::Nobody {
                true => {
                    let comments = mem::take(&mut s.comments);
                    let value = s.kids.swap_remove(0);
                    *s = value.with_comments(comments);
                }
                false if !last => s.val.clear(),
                false => {}
            }
        }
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

/// Whether a block ends in an `if` or a `match` with a way that gives no value, so that there
/// is none to hand on.
fn ends_in_nothing(b: &Node) -> bool {
    let gives_nothing = |way: &Node| match way.kids.last() {
        None => true,
        Some(last) => {
            let changes = matches!(
                last.kind,
                Kind::Assign | Kind::AssignIndex | Kind::AssignTuple
            );
            changes || ends_in_nothing(way)
        }
    };
    let Some(last) = b.kids.last().filter(|last| has_branches(last)) else {
        return false;
    };
    last.kids[1..].iter().any(|way| match way.kind {
        Kind::If => ends_in_nothing(&Node::new(Kind::Block, "", vec![way.clone()])),
        Kind::Arm => way.kids.last().is_some_and(gives_nothing),
        _ => gives_nothing(way),
    })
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
                // What it goes through came with a patch and can be a map.
                plain_loop(s, true);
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
/// In a program that `has_maps` the loop notes that it counts, see `names::is_counted`: `v` can
/// be one of them, whose entries have two parts of their own.
pub(super) fn plain_loop(s: &mut Node, has_maps: bool) {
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
            let mark = if has_maps { "," } else { "" };
            s.val = format!("{i}, {x}{mark}");
            let list = items.kids.swap_remove(0);
            s.kids[0] = list;
        }
    }
    // `(&map).enumerate()` is written `map.enumerate()`.
    while names::is_counted(&s.val) && s.kids[0].kind == Kind::Ref && s.kids[0].val == "&" {
        let list = s.kids[0].kids.swap_remove(0);
        s.kids[0] = list;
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
            let tail = if ends_in_nothing(body) {
                Tail::Nobody
            } else {
                Tail::Value
            };
            block(body, tail);
        }
        return;
    }
    // `list.iter_mut().find(..)` gives one of them where it is.
    let found = match n.val.as_str() {
        ".find" => Some(".find_mut"),
        ".first" | ".next" => Some(".first_mut"),
        ".last" => Some(".last_mut"),
        ".nth" => Some(".get_mut"),
        _ => None,
    };
    let is_searched =
        matches!(n.kids.first(), Some(k) if k.kind == Kind::Call && k.val == ".iter_mut");
    if let (Kind::Call, Some(name), true) = (n.kind, found, is_searched) {
        let list = n.kids.remove(0).kids.swap_remove(0);
        n.kids.insert(0, list);
        n.val = name.to_string();
    }
    // What a function, a field or an index belongs to is the place itself.
    let has_base = matches!(n.kind, Kind::Index | Kind::Field)
        || n.kind == Kind::Call && n.val.starts_with('.');
    let is_part = |k: &Node| k.val == "&mut" && super::changes::is_part(&k.kids[0]);
    // `m.entry(k).or_default().len()`
    let is_added = has_base
        && n.kind == Kind::Call
        && habits::is_new_entry(&n.kids[0])
        && !changes::is_known_change(&n.val[1..]);
    // What is made for a function to look at stays longer than what it takes.
    let is_seen = n.kind == Kind::Call && n.kids.first().is_some_and(changes::is_new_lent);
    if has_base && n.kids[0].kind == Kind::Ref && !is_part(&n.kids[0]) && !is_added && !is_seen {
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
