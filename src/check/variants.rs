//! Values of enums, and functions as values.

use crate::ast::{Kind, Node};
use crate::defs::last_part;
use crate::types::Ty;

use super::context::Cx;
use super::Checker;

/// What a name such as `Shape::Circle` was found to be.
#[derive(Clone, Copy)]
pub(super) struct Variant {
    pub(super) owner: &'static str,
    /// `None` when the enum has no variant of that name.
    pub(super) at: Option<usize>,
}

impl<'s> Checker<'s> {
    /// The variant a name stands for: `Shape::Circle`, or one of `some`, `none`,
    /// `ok` and `err`. `None` when it is no name of a variant.
    pub(super) fn find_variant(&self, name: &str, module: &str) -> Option<Variant> {
        let (owner, variant) = match name {
            "some" | "none" => ("option", name),
            "ok" | "err" => ("result", name),
            "Reverse" => ("Reverse", name),
            _ => {
                // `Name` of `struct Name(A);`, or `Name::Variant`.
                let own = self.sigs.find_type(name, module).filter(|own| {
                    let def = self.sigs.type_def(own);
                    let [only] = def.map_or(&[][..], |d| &d.members[..]) else {
                        return false;
                    };
                    def.is_some_and(|d| d.is_enum) && only.name == last_part(own)
                });
                match (own, name.rsplit_once("::")) {
                    (Some(own), _) => (own, last_part(own)),
                    (None, Some((owner, variant))) => {
                        (self.sigs.find_type(owner, module)?, variant)
                    }
                    (None, None) => return None,
                }
            }
        };
        let def = self.sigs.type_def(owner).filter(|d| d.is_enum)?;
        Some(Variant {
            owner,
            at: def.position(variant),
        })
    }

    pub(super) fn unknown_variant(&mut self, n: &Node, owner: &str, cx: &Cx<'_>) {
        let names: Vec<&str> = self
            .sigs
            .type_def(owner)
            .map(|d| d.names().collect())
            .unwrap_or_default();
        let variant = last_part(&n.val);
        let head = &n.val[..n.val.len() - variant.len()];
        let list = names.join(", ");
        let fix = self.member_you_mean(cx, n, (variant, owner), names.into_iter(), |best| {
            format!("{head}{best}")
        });
        let msg = format!("enum `{owner}` has no variant `{variant}`; it has {list}");
        self.error(cx, "E0104", n, msg, fix);
    }

    /// A value of an enum: the variant and what it holds.
    pub(super) fn make_variant<'a>(
        &mut self,
        n: &'a Node,
        found: Variant,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let sigs = self.sigs;
        let def = sigs.type_def(found.owner)?;
        let Some(at) = found.at else {
            self.unknown_variant(n, found.owner, cx);
            return None;
        };
        let member = &def.members[at];
        // `ok::<i64, string>(n)` says what nothing else may say.
        let written = cx.type_args.take().filter(|_| n.kind == Kind::Call);
        let args: Vec<Ty> = match written.filter(|w| w.len() == def.generics.len()) {
            Some(written) => written,
            None => def.generics.iter().map(|_| cx.fresh()).collect(),
        };
        let ty = Ty::with_args(found.owner, &args);
        // `Some::<u8>(x)`
        for (arg, written) in args.iter().zip(cx.type_args.take().unwrap_or_default()) {
            cx.unify(*arg, written);
        }
        self.adopt(ty, want, cx);
        cx.note_target(n, &format!("{}::{}", found.owner, member.name), &args);
        let slots: Vec<Ty> = member
            .slots
            .iter()
            .map(|s| self.sigs.filled(s.ty, &def.generics, &args))
            .collect();
        // `ok()` holds nothing, which is what `unit` is.
        if n.kids.is_empty()
            && !slots.is_empty()
            && n.kind == Kind::Call
            && slots.iter().all(|s| cx.unify(*s, Ty::Unit))
        {
            return Some(ty);
        }
        if n.kids.len() != slots.len() {
            let msg = format!(
                "`{}` holds {} value(s), found {}",
                n.val,
                slots.len(),
                n.kids.len()
            );
            self.error(cx, "E0202", n, msg, None);
            return None;
        }
        for (i, slot) in slots.iter().enumerate() {
            self.child(n, i, cx, |c, a, cx| c.handed_over(a, *slot, None, cx));
            self.has_room_in(&n.kids[i], member.slots[i].ty, cx);
        }
        Some(ty)
    }

    /// A function name used as a value. `None` when there is no such function.
    pub(super) fn function_value<'a>(
        &mut self,
        n: &'a Node,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        let (full, sig) = self.sigs.find_function(&n.val, cx.module)?;
        let refuse = if super::iterators::chained(sig.ret).is_some() {
            Some("gives its values one by one where it is called")
        } else if sig.wants_place {
            Some("has to know where it is called")
        } else if !sig.effects.is_empty() {
            Some("has effects, which the type of a function value cannot say")
        } else {
            None
        };
        if let Some(why) = refuse {
            let msg = format!("`{}` {why}, so it can only be called", n.val);
            // A lambda may do what the function does, and calling it from one changes nothing.
            let fix = (!sig.wants_place && !sig.params.is_empty()).then(|| {
                let names: Vec<String> = (1..=sig.params.len()).map(|i| format!("x{i}")).collect();
                let node = |kind: Kind, val: &str, kids| Node::new(kind, val, kids).at(n.span);
                let args = names.iter().map(|x| node(Kind::Var, x, vec![])).collect();
                let call = node(Kind::Call, &n.val, args);
                let mut kids: Vec<Node> =
                    names.iter().map(|x| node(Kind::Bind, x, vec![])).collect();
                kids.push(node(Kind::Block, "", vec![call]));
                let how = format!(
                    "call it from a lambda: |{0}| {1}({0})",
                    names.join(", "),
                    n.val
                );
                self.swap(cx, n, &node(Kind::Lambda, "", kids), how)
            });
            self.error(cx, "E0303", n, msg, fix);
            return Some(None);
        }
        let args: Vec<Ty> = sig.generics.iter().map(|_| cx.fresh()).collect();
        let fill = |t: &Ty| t.subst(&sig.generics, &args);
        let params: Vec<Ty> = sig.params.iter().map(fill).collect();
        let ret = fill(&sig.ret);
        cx.note_target(n, &full, &args);
        cx.has_values = true;
        Some(Some(Ty::Fn(Ty::leak_all(&params), ret.leak())))
    }
}
