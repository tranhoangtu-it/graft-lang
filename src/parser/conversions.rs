//! `impl From<A> for B`. A type can have several of these, which are told apart by what they
//! take; here each is a function with a name of its own.

use crate::ast::{Kind, Node};
use crate::types::Ty;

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
            return Ok(Vec::new());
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
                    self.conversions.insert(full, f.clone());
                    out.push(f);
                }
                Some(first)
                    if meaning(first)
                        .zip(meaning(&f))
                        .is_some_and(|(a, b)| a.same_tree(&b)) => {}
                Some(_) => {
                    let msg = format!("two ways to make a `{owner}` of a `{}`: a `&str` and a `String` are one type here, so only one `From` can be there for them", from.name());
                    return self.err("E0103", msg);
                }
            }
        }
        Ok(out)
    }
}
