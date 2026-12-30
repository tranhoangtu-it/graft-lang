//! The `clone` that a program writes for a type of its own.
//!
//! An element that a list hands out, a value that a function only looks at, what an `Rc`
//! shares: all of these are copies here, made part by part, and no program can tell them
//! from the value itself. That holds as long as a copy is nothing but a copy. So a `clone`
//! written by hand may do what the derived one does and nothing else: one that counted or
//! printed would run where Rust runs none, and would not where a list around the value is
//! copied.

use super::Checker;
use crate::ast::{Kind, Node};
use crate::defs::{last_part, TypeDef};
use crate::types::{Ty, BUILTIN_TYPES};

/// Whether `n` is the value called `of` or a copy of it: `self.name`, `self.name.clone()`.
fn is_copy_of(n: &Node, of: &str) -> bool {
    // A part gets a value of its own type, and each of these gives one only as a copy.
    let copies = [".clone", "clone", ".to_owned", ".to_vec", ".to_string"];
    match (n.kind, n.val.as_str()) {
        (Kind::Var, name) => name == of,
        (Kind::Call, name) if !copies.contains(&name) => false,
        (Kind::Call | Kind::Ref, _) | (Kind::Unary, "*") => {
            matches!(n.kids.as_slice(), [inner] if is_copy_of(inner, of))
        }
        _ => false,
    }
}

/// The value that a block gives, for one that does nothing else.
fn only_value(block: &Node) -> Option<&Node> {
    match block.kids.as_slice() {
        [one] if one.kind == Kind::Return => one.kids.first(),
        [one] if one.kind == Kind::Match => Some(one),
        _ => None,
    }
}

/// Whether `made` is the variant that `pattern` took apart, with a copy of each of its
/// values in its place. `count` is how many values the variant has.
fn is_same_variant(pattern: &Node, made: &Node, count: usize) -> bool {
    if last_part(&pattern.val) != last_part(&made.val) || pattern.kids.len() != count {
        return false;
    }
    match made.kind {
        Kind::Var => count == 0,
        Kind::Call => {
            let mut pairs = pattern.kids.iter().zip(&made.kids);
            made.kids.len() == count
                && pairs
                    .all(|(bind, value)| bind.kind == Kind::Bind && is_copy_of(value, &bind.val))
        }
        Kind::StructLit => {
            let bound = |field: &str| {
                let named = pattern.kids.iter().find(|p| p.val == field)?;
                let bind = named.kids.first().filter(|b| b.kind == Kind::Bind)?;
                Some(bind.val.as_str())
            };
            let is_copy = |init: &Node| match (bound(&init.val), init.kids.first()) {
                (Some(bind), Some(value)) => is_copy_of(value, bind),
                _ => false,
            };
            made.kids.len() == count && made.kids.iter().all(is_copy)
        }
        _ => false,
    }
}

/// Whether `value` is a copy of `self`, a value of the type `def`, made part by part.
fn is_plain_copy(value: &Node, def: &TypeDef) -> bool {
    let of_self = |part: &str| format!("self.{part}");
    match value.kind {
        // `*self`
        Kind::Var | Kind::Unary => is_copy_of(value, "self"),
        Kind::StructLit if !def.is_enum => {
            let is_copy = |init: &Node| {
                let value = init.kids.first();
                init.kind == Kind::FieldInit
                    && value.is_some_and(|v| is_copy_of(v, &of_self(&init.val)))
            };
            value.kids.len() == def.members.len() && value.kids.iter().all(is_copy)
        }
        // A struct whose fields have numbers is an enum of one variant.
        Kind::Call => {
            let [only] = def.members.as_slice() else {
                return false;
            };
            let mut numbered = value.kids.iter().enumerate();
            only.name == last_part(&value.val)
                && value.kids.len() == only.slots.len()
                && numbered.all(|(i, v)| is_copy_of(v, &of_self(&i.to_string())))
        }
        Kind::Match if def.is_enum => {
            let Some((on, arms)) = value.kids.split_first() else {
                return false;
            };
            let is_same = |arm: &Node| {
                let [pattern, block] = arm.kids.as_slice() else {
                    return false;
                };
                let variant = def.position(last_part(&pattern.val));
                let count = variant.map(|at| def.members[at].slots.len());
                match (only_value(block), count) {
                    (Some(made), Some(count)) => is_same_variant(pattern, made, count),
                    _ => false,
                }
            };
            is_copy_of(on, "self") && arms.iter().all(is_same)
        }
        _ => false,
    }
}

impl Checker<'_> {
    /// Reports a `clone` for a type of the program that does more than copy the value part
    /// by part. `of` is the type of its first parameter.
    pub(super) fn check_own_clone(&mut self, f: &Node, of: Option<Ty>) {
        let takes_self = matches!(f.kids[0].kids.as_slice(), [only] if only.val == "self");
        if last_part(&f.val) != "clone" || !takes_self || self.sigs.runtime {
            return;
        }
        // A type that leads to another one and has no copy of its own: `names.deref().clone()`.
        let gives = self.sigs.function(&f.val).map(|sig| sig.ret.target());
        if gives.is_some_and(|ty| Some(ty) != of.map(Ty::target)) {
            return;
        }
        let Some(Ty::Named(name, _)) = of.map(Ty::target) else {
            return;
        };
        let Some(def) = self
            .sigs
            .type_def(name)
            .filter(|_| !BUILTIN_TYPES.contains(&name))
        else {
            return;
        };
        let body = &f.kids[3];
        if only_value(body).is_some_and(|value| is_plain_copy(value, def)) {
            return;
        }
        let msg = format!(
            "a `clone` written for `{name}` can only copy the value part by part, as `#[derive(Clone)]` does: where a list, an `Option` or a struct around a `{name}` is copied, and where Rust lends or shares one, its parts are copied without this function, so what else it does would not happen there. Derive `Clone` and give this function another name, as in `fn copied(&self) -> {name}`"
        );
        self.emit("E0516", msg, body.span, f.val.clone(), None);
    }
}
