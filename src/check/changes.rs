//! Whether the code under a `match` or a loop changes what its pattern binds.

use crate::ast::{Kind, Node};
use crate::defs::{last_part, LIBRARY};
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

impl Checker<'_> {
    /// Whether a function of this name may change its argument `at`.
    fn may_change(&self, name: &str, at: usize, module: &str) -> bool {
        let takes = |full: &str| {
            let param = self.sigs.function(full).and_then(|f| f.params.get(at));
            matches!(param, Some(Ty::Ref(_, true) | Ty::Slice(_, true)))
        };
        let kinds = self.sigs.receivers(name).unwrap_or_default();
        takes(&format!("{module}::{name}"))
            || takes(name)
            || takes(&format!("{LIBRARY}::{name}"))
            || kinds
                .iter()
                .any(|kind| takes(&format!("{LIBRARY}::{kind}::{name}")))
    }

    fn changes(&self, n: &Node, name: &str, module: &str) -> bool {
        let is_in = |place: &Node| root(place) == Some(name);
        let here = match n.kind {
            Kind::Assign => n.val.split('.').next() == Some(name),
            Kind::AssignIndex => is_in(&n.kids[0]),
            Kind::Ref => n.val == "&mut" && is_in(n),
            Kind::Call => {
                let function = last_part(n.val.trim_start_matches('.'));
                n.kids
                    .iter()
                    .enumerate()
                    .any(|(i, a)| is_in(a) && self.may_change(function, i, module))
            }
            Kind::Match => is_in(&n.kids[0]) && self.arms_change(n, module),
            Kind::ForEach => is_in(&n.kids[0]) && self.loop_changes(n, module),
            _ => false,
        };
        here || n.kids.iter().any(|k| self.changes(k, name, module))
    }

    /// Whether an arm of a `match` changes what it binds.
    fn arms_change(&self, n: &Node, module: &str) -> bool {
        n.kids[1..].iter().any(|arm| {
            let Some((body, patterns)) = arm.kids.split_last() else {
                return false;
            };
            patterns
                .iter()
                .flat_map(|p| p.kids.iter().filter(|b| b.kind == Kind::Bind).chain([p]))
                .any(|b| self.changes(body, &b.val, module))
        })
    }

    /// Whether the body of a loop changes the elements it is given.
    fn loop_changes(&self, s: &Node, module: &str) -> bool {
        let name = s.val.rsplit(", ").next().unwrap_or(&s.val);
        self.changes(&s.kids[1], name, module)
    }

    /// Whether a `match` or a loop over something that is reached through a `&mut`
    /// changes it in place.
    pub(super) fn changes_lent(&self, n: &Node, looked: &Looked, cx: &Cx<'_>) -> bool {
        let lent = looked
            .var()
            .and_then(|v| cx.vars[v].ty)
            .is_some_and(|ty| matches!(ty, Ty::Ref(_, true) | Ty::Slice(_, true)));
        lent && match n.kind {
            Kind::Match => self.arms_change(n, cx.module),
            _ => self.loop_changes(n, cx.module),
        }
    }
}
