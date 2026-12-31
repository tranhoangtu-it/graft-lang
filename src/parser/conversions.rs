//! `impl From<A> for B`. A type can have several of these, which are told apart by what they
//! take; here each is a function with a name of its own.

use crate::ast::{Kind, Node};
use crate::types::Ty;

use super::by_argument::{hands_on, sense};
use super::habits::{kept, looked_at};
use super::{Parser, R};

/// The name of a type as part of the name of a function.
pub(super) fn words_of(ty: Ty) -> String {
    let text = ty.name();
    let words = text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    let words: Vec<&str> = words.filter(|w| !w.is_empty()).collect();
    words.join("_")
}

/// What a function that makes a value of something of type `from` is called.
fn name_of(from: Ty) -> String {
    format!("from_{}", words_of(from))
}

/// The tree without the copies that are made in it. `own` is the name of the parameter.
fn without_copies(n: &Node, own: &str) -> Node {
    let copies = [
        "to_string",
        ".to_string",
        "clone",
        ".clone",
        ".to_vec",
        ".into",
    ];
    if n.kind == Kind::Call && n.kids.len() == 1 && copies.contains(&n.val.as_str()) {
        return without_copies(&looked_at(n.kids[0].clone()), own);
    }
    let kids = n.kids.iter().map(|k| without_copies(k, own)).collect();
    let val = match n.kind == Kind::Var && n.val == own {
        true => "it",
        false => &n.val,
    };
    Node::new(n.kind, val, kids)
}

/// What the function does, whatever it calls its parameter.
pub(super) fn meaning(function: &Node) -> Option<Node> {
    let own = &function.kids[0].kids.first()?.val;
    Some(without_copies(&function.kids[3], own))
}

/// The `into_iter` of an `impl IntoIterator for &mut Name` as a function that lends the list a
/// loop changes the elements of: `self.items.iter_mut()` is a place in `self`. `None` for one
/// that goes through something else, which a loop here cannot change.
fn changed_in_place(mut f: Node) -> Option<Node> {
    let ret = f.kids[1].ty.get();
    let Some(list @ Ty::Vec(_)) = ret.filter(|_| f.kind == Kind::Fn) else {
        return None;
    };
    let body = &mut f.kids[3];
    let [value] = body.kids.as_mut_slice() else {
        return None;
    };
    let value = match value.kind {
        Kind::Return => value.kids.first_mut()?,
        _ => value,
    };
    let span = value.span;
    let inner = match value.kind {
        Kind::Call if value.val == ".iter_mut" => value.kids.first()?.clone(),
        Kind::Ref if value.val == "&mut" => value.kids.first()?.clone(),
        _ => return None,
    };
    if !super::habits::is_place(&inner) {
        return None;
    }
    *value = Node::new(Kind::Ref, "&mut", vec![inner]).at(span);
    let own = f.kids[0].kids.first_mut()?;
    let changed = Ty::Ref(own.kids[0].ty.get()?.target().leak(), true);
    own.kind = Kind::Param;
    own.kids[0] = Node::new(Kind::Type, changed.name(), vec![]).at(own.span);
    own.kids[0].ty.set(changed);
    // `type Item = &'a mut T;`
    let elem = list.element().map_or(list, Ty::target);
    let place = Ty::Ref(Ty::Vec(elem.leak()).leak(), true);
    let ty = Node::new(Kind::Type, place.name(), vec![]).at(f.kids[1].span);
    ty.ty.set(place);
    f.kids[1] = ty;
    f.val = CHANGED.to_string();
    Some(f)
}

/// What the function is called that lends what `for x in &mut value` goes through.
pub(crate) const CHANGED: &str = "into_iter_mut";

impl Parser {
    /// The functions of an `impl IntoIterator for owner`. A loop looks at a list, whether that
    /// is lent to it or not, so one `into_iter` that looks at `self` is enough. What a loop
    /// changes in place cannot be given by one.
    pub(super) fn gone_through(
        &mut self,
        owner: &str,
        changes: bool,
        items: Vec<Node>,
    ) -> R<Vec<Node>> {
        if changes {
            return Ok(items.into_iter().filter_map(changed_in_place).collect());
        }
        let mut out = Vec::with_capacity(items.len());
        for mut f in items {
            if let Some(own) = f.kids[0].kids.first_mut().filter(|_| f.kind == Kind::Fn) {
                if let Some(ty @ Ty::Named(..)) = own.kids[0].ty.get() {
                    let seen = Ty::Ref(ty.leak(), false);
                    own.kids[0].val = seen.name();
                    own.kids[0].ty.set(seen);
                    own.kind = Kind::Param;
                }
            }
            let full = format!("{owner}::{}", f.val);
            match self.conversions.get(&full) {
                Some(first) if f.kind == Kind::Fn => {
                    let same = meaning(first)
                        .zip(meaning(&f))
                        .is_some_and(|(a, b)| a.same_tree(&b));
                    if !same {
                        let msg = format!("two loops over a `{owner}` that go through different things; a loop looks at a value in one way here");
                        return self.err("E0103", msg);
                    }
                }
                _ => {
                    self.conversions.insert(full, f.clone());
                    out.push(f);
                }
            }
        }
        Ok(out)
    }

    /// The functions of an `impl From<from> for owner`. A text is of one type here, so of
    /// those for `&str` and `String` one is enough.
    pub(super) fn made_from(&mut self, owner: &str, from: Ty, items: Vec<Node>) -> R<Vec<Node>> {
        let mut out = Vec::with_capacity(items.len());
        for mut f in items {
            if f.kind != Kind::Fn || f.val != "from" {
                out.push(f);
                continue;
            }
            let hands_on = hands_on(&f);
            f.val = name_of(from);
            if let Some(ty) = f.kids[0].kids.first().map(|p| &p.kids[0]) {
                // What it is made of is handed over.
                let own = ty.ty.get().map_or(from, |t| match t {
                    Ty::Ref(Ty::String, false) | Ty::Slice(_, false) => kept(t),
                    t => t,
                });
                let node = Node::new(Kind::Type, own.name(), vec![]).at(ty.span);
                node.ty.set(own);
                f.kids[0].kids[0].kids[0] = node;
            }
            let full = format!("{owner}::{}", f.val);
            match self.conversions.get(&full) {
                None => {
                    if hands_on {
                        self.handing.push(full.clone());
                    }
                    self.conversions.insert(full, f.clone());
                    out.push(f);
                }
                Some(first) if hands_on || sense(first).same_tree(&sense(&f)) => {}
                Some(_) if self.handing.contains(&full) => {
                    // `Name::from(text.as_str())`: the other one says how it is made.
                    self.superseded.push(full.clone());
                    self.handing.retain(|name| *name != full);
                    self.conversions.insert(full, f.clone());
                    out.push(f);
                }
                Some(_) => {
                    let msg = format!("two ways to make a `{owner}` of a `{}`: a `&str` and a `String` are one type here, so only one `From` can be there for them", from.name());
                    return self.err("E0103", msg);
                }
            }
        }
        Ok(out)
    }
}
