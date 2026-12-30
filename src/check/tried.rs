//! `try_fold` and `try_for_each`, which go on as long as their function says so. Rust has one
//! of each for all that can say it; here there is one for an `option`, a `result` and a
//! `ControlFlow` each, and what the function gives decides.

use crate::ast::Node;
use crate::defs::Signatures;
use crate::types::{Ty, CONTROL_FLOW};

use super::calls::Callee;
use super::context::Cx;
use super::places::Looked;
use super::Checker;

/// The functions there are more than one of, and the one that is read for a call at first.
fn open(full: &str) -> Option<(&'static str, &'static str)> {
    match full {
        "std::vec::try_fold" => Some(("std::vec::try_fold", "std::vec::try_fold_any")),
        "std::vec::try_for_each" => Some(("std::vec::try_for_each", "std::vec::try_for_each_any")),
        _ => None,
    }
}

impl<'s> Checker<'s> {
    /// The call of `try_fold` or `try_for_each`, whatever its function gives. `None` for a call
    /// of another function.
    pub(super) fn tried_for_each<'a>(
        &mut self,
        n: &'a Node,
        full: &str,
        first: &mut Option<Looked>,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        let (own, any) = open(full)?;
        Some(self.going_on(n, own, any, first.take(), want, cx))
    }

    fn going_on<'a>(
        &mut self,
        n: &'a Node,
        own: &str,
        any: &str,
        first: Option<Looked>,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let sigs: &'s Signatures = self.sigs;
        let callee = Callee {
            sig: sigs.function(any)?,
            full: any.to_string(),
            fits: true,
            of: None,
        };
        // What the function around the call returns says what goes wrong.
        let given = cx.fresh();
        if let Some(want @ Ty::Named("option" | "result" | CONTROL_FLOW, _)) =
            want.map(|t| cx.resolve(t))
        {
            cx.unify(given, want);
        }
        let given = cx.resolve(given);
        let name = crate::defs::last_part(own);
        let want = Some(given).filter(|t| !matches!(t, Ty::Infer(_)));
        let made = self.call_function(n, name, callee, first, want, cx)?;
        let Some(Ty::Named(_, types)) = n.target.get() else {
            return Some(made);
        };
        let made = cx.resolve(made);
        let (end, inside, why) = match made {
            Ty::Named("option", [inside]) => ("", *inside, None),
            Ty::Named("result", [inside, why]) => ("_ok", *inside, Some(*why)),
            Ty::Named(CONTROL_FLOW, [why, inside]) => ("_flow", *inside, Some(*why)),
            _ => {
                let msg = format!(
                    "the function of `{name}` says whether to go on by an `Option`, a `Result` or a `ControlFlow`, and this one gives a `{}`",
                    made.name()
                );
                self.error(cx, "E0201", n, msg, None);
                return None;
            }
        };
        let before = match types {
            [_, start, _] => cx.resolve(*start),
            _ => Ty::Unit,
        };
        if !cx.unify(inside, before) {
            let msg = format!(
                "the function of `{name}` goes on with a `{}`, and gives a `{}` here",
                before.name(),
                cx.resolve(inside).name()
            );
            self.error(cx, "E0201", n, msg, None);
            return None;
        }
        let mut all: Vec<Ty> = types[..types.len() - 1].to_vec();
        all.extend(why);
        cx.note_target(n, &format!("{own}{end}"), &all);
        Some(cx.resolve(made))
    }
}
