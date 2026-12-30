//! `f.debug_struct("P").field("x", &self.x).finish()` in a function for `Debug`. The functions of
//! these builders have the same names whatever they build, and names that types of a program have
//! as well. So each gets the name of what it does here, see `debug.gft`.

use crate::ast::{Kind, Node};

/// What is built.
#[derive(Clone, Copy, PartialEq)]
enum Built {
    Struct,
    Tuple,
    List,
    Set,
    Map,
}

/// Reads the calls of builders for the text `out` in the body of a function.
pub(super) fn settle(body: &mut Node, out: &str) {
    let mut builders = Builders {
        out,
        known: Vec::new(),
    };
    builders.settle(body);
}

struct Builders<'o> {
    out: &'o str,
    /// The variables that hold one.
    known: Vec<(String, Built)>,
}

impl Builders<'_> {
    /// What an expression builds, if it does.
    fn built(&self, n: &Node) -> Option<Built> {
        let first = n.kids.first();
        match n.kind {
            Kind::Var => {
                let known = self.known.iter().rev().find(|(name, _)| *name == n.val);
                known.map(|(_, built)| *built)
            }
            Kind::Ref => self.built(first?),
            Kind::Call if first.is_some_and(|f| f.kind == Kind::Var && f.val == self.out) => {
                match n.val.as_str() {
                    ".debug_struct" => Some(Built::Struct),
                    ".debug_tuple" => Some(Built::Tuple),
                    ".debug_list" => Some(Built::List),
                    ".debug_set" => Some(Built::Set),
                    ".debug_map" => Some(Built::Map),
                    _ => None,
                }
            }
            Kind::Call if NAMES.iter().any(|(_, _, _, name)| *name == n.val) => self.built(first?),
            _ => None,
        }
    }

    fn settle(&mut self, n: &mut Node) {
        for kid in &mut n.kids {
            self.settle(kid);
        }
        match n.kind {
            // `d.field("x", &self.x);`: the text has it, and what comes back is `d` again.
            Kind::Block => {
                for s in &mut n.kids {
                    let value = if s.kind == Kind::ExprStmt {
                        &s.kids[0]
                    } else {
                        &*s
                    };
                    if self.built(value).is_some() && !ends(value) {
                        let (call, span) = (value.clone(), s.span);
                        let any = Node::new(Kind::Type, "_", vec![]).at(span);
                        *s = Node::new(Kind::Let, "_", vec![any, call]).at(span);
                    }
                }
            }
            Kind::Let | Kind::LetMut => {
                if let Some(built) = n.kids.get(1).and_then(|init| self.built(init)) {
                    self.known.push((n.val.clone(), built));
                    n.kind = Kind::Let;
                }
            }
            // `.finish()?`: there is nothing that could go wrong.
            Kind::Try if n.kids.iter().any(ends) => {
                let value = n.kids.swap_remove(0);
                *n = value;
            }
            Kind::Call if !n.kids.is_empty() => {
                let Some(built) = self.built(&n.kids[0]) else {
                    return;
                };
                if n.kids[0].kind == Kind::Ref {
                    let inner = n.kids[0].kids.swap_remove(0);
                    n.kids[0] = inner;
                }
                let count = n.kids.len();
                let found = NAMES.iter().find(|(of, name, takes, _)| {
                    *name == n.val && *takes == count && of.is_none_or(|of| of == built)
                });
                if let Some((_, _, _, own)) = found {
                    n.val = own.to_string();
                }
                if matches!(n.val.as_str(), ".parts" | ".pairs") {
                    // Whatever gives them, they are a list there.
                    let all = n.kids.pop();
                    let span = n.span;
                    n.kids.extend(all.map(|all| {
                        let all = super::habits::looked_at(all);
                        Node::new(Kind::Call, ".to_vec", vec![all]).at(span)
                    }));
                }
            }
            _ => {}
        }
    }
}

/// The functions: of what, their names in Rust, how many values they take with the builder, and
/// their names here.
const NAMES: [(Option<Built>, &str, usize, &str); 12] = [
    (Some(Built::Struct), ".field", 3, ".part_named"),
    (Some(Built::Tuple), ".field", 2, ".part"),
    (Some(Built::List), ".entry", 2, ".part"),
    (Some(Built::Set), ".entry", 2, ".part"),
    (Some(Built::List), ".entries", 2, ".parts"),
    (Some(Built::Set), ".entries", 2, ".parts"),
    (Some(Built::Map), ".entry", 3, ".pair"),
    (Some(Built::Map), ".entries", 2, ".pairs"),
    (Some(Built::Map), ".key", 2, ".key_of_pair"),
    (Some(Built::Map), ".value", 2, ".value_of_pair"),
    (None, ".finish", 1, ".end_parts"),
    (None, ".finish_non_exhaustive", 1, ".end_open"),
];

/// Whether a call ends what is built.
pub(super) fn ends(n: &Node) -> bool {
    n.kind == Kind::Call && matches!(n.val.as_str(), ".end_parts" | ".end_open")
}
