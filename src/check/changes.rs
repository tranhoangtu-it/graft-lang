//! Whether the code under a `match` or a loop changes what its pattern binds.

use std::collections::HashSet;

use crate::ast::{Kind, Node};
use crate::defs::{last_part, module_of, LIBRARY};
use crate::names;
use crate::types::Ty;

use super::context::Cx;
use super::places::Looked;
use super::Checker;

/// The variable a place is in, or is reached from.
fn root(n: &Node) -> Option<&str> {
    match n.kind {
        Kind::Var => n.val.split('.').next(),
        Kind::Field | Kind::Index | Kind::Ref => root(&n.kids[0]),
        _ => None,
    }
}

/// Where the functions are that code about some value can call.
struct Reach<'a> {
    module: &'a str,
    /// The modules of the types the value is made of: `item.f()` finds what is there.
    beside: Vec<&'static str>,
}

/// The variables a loop, or an arm of a `match`, declares.
fn declares(n: &Node, name: &str) -> bool {
    match n.kind {
        Kind::ForRange | Kind::ForThrough | Kind::ForEach => names::all(&n.val).any(|v| v == name),
        Kind::Arm => n.kids.iter().any(|p| {
            let has_name = |b: &Node| names::all(&b.val).any(|v| v == name);
            p.kind == Kind::Pattern && (has_name(p) || p.kids.iter().any(has_name))
        }),
        _ => false,
    }
}

impl Checker<'_> {
    /// Whether a function of this name may change its argument `at`.
    fn may_change(&self, name: &str, at: usize, reach: &Reach<'_>) -> bool {
        let takes = |full: &str| {
            let param = self.sigs.function(full).and_then(|f| f.params.get(at));
            matches!(param, Some(Ty::Ref(_, true) | Ty::Slice(_, true)))
        };
        let kinds = self.sigs.receivers(name).unwrap_or_default();
        takes(&format!("{}::{name}", reach.module))
            || takes(name)
            || takes(&format!("{LIBRARY}::{name}"))
            || reach.beside.iter().any(|m| takes(&format!("{m}::{name}")))
            || kinds
                .iter()
                .any(|kind| takes(&format!("{LIBRARY}::{kind}::{name}")))
    }

    fn changes(&self, n: &Node, name: &str, reach: &Reach<'_>) -> bool {
        let is_in = |place: &Node| root(place) == Some(name);
        let here = match n.kind {
            Kind::Assign => n.val.split('.').next() == Some(name),
            Kind::AssignIndex => is_in(&n.kids[0]),
            Kind::AssignTuple => n.kids[..n.kids.len() - 1].iter().any(is_in),
            Kind::Ref => n.val == "&mut" && is_in(n),
            Kind::Call => {
                let function = last_part(n.val.trim_start_matches('.'));
                n.kids
                    .iter()
                    .enumerate()
                    .any(|(i, a)| is_in(a) && self.may_change(function, i, reach))
            }
            Kind::Match => is_in(&n.kids[0]) && self.arms_change(n, reach),
            Kind::ForEach => is_in(&n.kids[0]) && self.loop_changes(n, reach),
            _ => false,
        };
        if here {
            return true;
        }
        let body = usize::from(declares(n, name));
        for k in &n.kids[..n.kids.len() - body] {
            if self.changes(k, name, reach) {
                return true;
            }
            // From here on the name is that of another variable.
            let is_let = matches!(k.kind, Kind::Let | Kind::LetMut | Kind::LetTuple);
            if is_let && names::all(&k.val).any(|v| v == name) {
                return false;
            }
        }
        false
    }

    /// Whether an arm of a `match` changes what it binds.
    fn arms_change(&self, n: &Node, reach: &Reach<'_>) -> bool {
        n.kids[1..].iter().any(|arm| {
            let Some((body, patterns)) = arm.kids.split_last() else {
                return false;
            };
            patterns
                .iter()
                .flat_map(|p| p.kids.iter().filter(|b| b.kind == Kind::Bind).chain([p]))
                .flat_map(|b| names::all(&b.val))
                .any(|name| self.changes(body, name, reach))
        })
    }

    /// Whether the body of a loop changes the elements it is given.
    fn loop_changes(&self, s: &Node, reach: &Reach<'_>) -> bool {
        let (_, element) = names::of_loop(&s.val);
        names::all(element).any(|name| self.changes(&s.kids[1], name, reach))
    }

    /// The modules of all types a value of type `ty` can have inside.
    fn modules_in(&self, ty: Ty) -> Vec<&'static str> {
        let mut modules = Vec::new();
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            match t {
                Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => pending.push(*t),
                Ty::Named(name, args) => {
                    pending.extend_from_slice(args);
                    let Some(def) = self.sigs.type_def(name).filter(|_| seen.insert(name)) else {
                        continue;
                    };
                    let module = module_of(name);
                    if !module.is_empty() && !modules.contains(&module) {
                        modules.push(module);
                    }
                    pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                }
                _ => {}
            }
        }
        modules
    }

    /// Whether a `match` or a loop over something that is reached through a `&mut`
    /// changes it in place.
    pub(super) fn changes_lent(&self, n: &Node, looked: &Looked, cx: &Cx<'_>) -> bool {
        let lent = looked
            .var()
            .and_then(|v| cx.vars[v].ty)
            .is_some_and(|ty| matches!(ty, Ty::Ref(_, true) | Ty::Slice(_, true)));
        if !lent {
            return false;
        }
        let reach = Reach {
            module: cx.module,
            beside: self.modules_in(cx.resolve(looked.ty)),
        };
        match n.kind {
            Kind::Match => self.arms_change(n, &reach),
            _ => self.loop_changes(n, &reach),
        }
    }
}
