//! Which types may stand where, and types that do not exist.

use crate::ast::Node;
use std::collections::HashSet;

use crate::defs::{last_part, written_type, Member, Signatures};
use crate::diag::Fix;
use crate::parser::number_of;
use crate::patch::PatchOp;
use crate::projected::follows;
use crate::suggest::closest;
use crate::types::{intern, is_entry, is_tuple, Ty, BUILTIN_TYPES};

use super::context::Cx;
use super::{foreign, Checker};

/// Where a type is written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Position {
    Parameter,
    Result,
    Variable,
    Constant,
    /// A field or a value of a variant.
    Stored,
}

impl Checker<'_> {
    /// Checks the type node at the end of `cx.path` and returns its type with all
    /// names resolved, `None` when something is wrong with it.
    pub(super) fn check_type(&mut self, n: &Node, at: Position, cx: &Cx<'_>) -> Option<Ty> {
        let ty = self
            .sigs
            .resolve_type(written_type(n), cx.module, &cx.generics);
        self.check_given(n, ty, at, cx)
    }

    /// The type of a variable, in which `_` leaves it to the value to say more: `vec<_>`.
    pub(super) fn variable_type(&mut self, n: &Node, cx: &mut Cx<'_>) -> Option<Ty> {
        let ty = self
            .sigs
            .resolve_type(written_type(n), cx.module, &cx.generics);
        let ty = ty.map(&mut |t| matches!(t, Ty::Named("_", _)).then(|| cx.fresh()));
        self.check_given(n, ty, Position::Variable, cx)
    }

    pub(super) fn check_given(
        &mut self,
        n: &Node,
        ty: Ty,
        at: Position,
        cx: &Cx<'_>,
    ) -> Option<Ty> {
        // The library has errors that hold nothing, as Rust has them.
        if ty.is_scalar() || ty == Ty::Unit && self.sigs.runtime {
            return Some(ty);
        }
        if !self.names_exist(n, ty, cx) {
            return None;
        }
        // Only a type parameter with `const` takes a number.
        let holds = |t: Ty| matches!(t.element(), Some(e) if number_of(e).is_some());
        if number_of(ty.target()).is_some() || ty.any(&mut |t| holds(t)) {
            let msg = "a number stands here where a type is called for".to_string();
            self.error(cx, "E0504", n, msg, None);
            return None;
        }
        let write = |better: String| {
            let what = format!("write `{better}`");
            Fix::new(what, PatchOp::replace(cx.path_str(), n.hash(), better))
        };
        // The library says what its functions for chains take, and gives lists of the places of
        // elements that there is no copy of.
        let is_known = matches!(ty, Ty::Named("iter", _)) || super::lending::keeps_place(ty);
        let is_library = self.sigs.runtime && is_known;
        if let Some((msg, better)) = misplaced(ty, at).filter(|_| !is_library) {
            let fix = better.map(write);
            self.error(cx, "E0401", n, msg, fix);
            return None;
        }
        Some(ty)
    }

    /// Every name in the type is declared and has the right number of arguments.
    pub(super) fn names_exist(&mut self, n: &Node, ty: Ty, cx: &Cx<'_>) -> bool {
        let mut wrong = None;
        let mut objects = Vec::new();
        let sigs = self.sigs;
        ty.any(&mut |t| {
            if let Ty::Dyn(..) = t {
                objects.push(t);
            }
            let Ty::Named(name, args) = t else {
                return false;
            };
            wrong = match sigs.type_def(name) {
                None if number_of(t).is_some() || follows(name) => None,
                None => Some((name, None)),
                Some(def) if def.generics.len() != args.len() => {
                    Some((name, Some((def.generics.len(), args.len()))))
                }
                _ => None,
            };
            wrong.is_some()
        });
        let Some((name, arity)) = wrong else {
            return objects.into_iter().all(|of| self.trait_exists(n, of, cx));
        };
        if let Some((takes, given)) = arity {
            let msg = format!("type `{name}` takes {takes} type argument(s), found {given}");
            self.error(cx, "E0505", n, msg, None);
            return false;
        }
        let replace = |better: String| {
            let written = written_type(n);
            let fixed = written.map(&mut |t| match t {
                Ty::Named(m, args) if last_part(m) == last_part(name) => {
                    Ty::parse(&better).map(|b| match b {
                        Ty::Named(b, _) => Ty::with_args(b, args),
                        b => b,
                    })
                }
                _ => None,
            });
            Fix::new(
                format!("did you mean `{better}`?"),
                PatchOp::replace(cx.path_str(), n.hash(), fixed.name()),
            )
        };
        let mut hint = String::new();
        let fix = match foreign::type_name(ty, name) {
            // One that takes types and was not given any.
            Some(better) if better == ty.name() => {
                hint = "; `vec`, `map`, `option` and `result` are written with what they hold, as in `option<i64>`".to_string();
                None
            }
            Some(better) => Some(Fix::new(
                format!("write `{better}`"),
                PatchOp::replace(cx.path_str(), n.hash(), better),
            )),
            None => {
                let mut known = BUILTIN_TYPES.to_vec();
                known.extend(self.sigs.type_names(cx.module));
                closest(name, &known).map(|near| {
                    let fix = replace(near.name);
                    if near.sure {
                        fix
                    } else {
                        fix.guess()
                    }
                })
            }
        };
        if fix.is_none() && hint.is_empty() {
            hint = self.no_module(name);
        }
        let of_param = name
            .split_once("::")
            .filter(|(of, _)| cx.generics.contains(of));
        if let Some((_, own)) = of_param {
            let msg = format!(
                "a trait has no types that others can name, so there is no `{name}`; let the trait take it, as in `trait Name<{own}>`"
            );
            self.error(cx, "E0504", n, msg, None);
            return false;
        }
        let msg = format!("unknown type `{name}`{hint}");
        self.error(cx, "E0504", n, msg, fix);
        false
    }
}

/// Why a type cannot stand where it does, and what to write instead.
fn misplaced(ty: Ty, at: Position) -> Option<(String, Option<String>)> {
    match (ty, at) {
        // The place in the map comes with them.
        (Ty::Named(name, _), _) if is_entry(name) => None,
        (Ty::Ref(Ty::Named(name, _), _), Position::Parameter) if is_entry(name) => None,
        (Ty::Arr(e, _), Position::Parameter) => {
            if let Some(found) = misplaced(*e, Position::Stored) {
                return Some(found);
            }
            let better = format!("&[{}]", e.name());
            Some((
                format!(
                    "a parameter cannot be an array; take a borrow `{better}` or `&mut [{}]`",
                    e.name()
                ),
                Some(better),
            ))
        }
        (Ty::Arr(e, _), Position::Variable | Position::Constant) => {
            if matches!(*e, Ty::Arr(..) | Ty::Vec(_) | Ty::String | Ty::Dyn(..)) {
                let better = format!("vec<{}>", e.name());
                return Some((
                    format!("array elements are plain values; use `{better}`"),
                    Some(better),
                ));
            }
            misplaced(*e, Position::Stored)
        }
        (Ty::Arr(e, _), _) => {
            let better = format!("vec<{}>", e.name());
            Some((
                format!("an array stays in the function that declares it; use `{better}` here"),
                Some(better),
            ))
        }
        (Ty::Ref(t, _), Position::Parameter) => match *t {
            Ty::Ref(..) | Ty::Slice(..) | Ty::Unit | Ty::Infer(_) => {
                Some((format!("`{}` borrows a borrow", ty.name()), None))
            }
            Ty::Arr(e, _) => {
                let better = ty.name().replace(&t.name(), &format!("[{}]", e.name()));
                Some((
                    format!("a borrowed array is written without its length: `{better}`"),
                    Some(better),
                ))
            }
            inner => misplaced(inner, Position::Stored),
        },
        (Ty::Slice(e, _), Position::Parameter) => misplaced(*e, Position::Stored),
        // A place in what the function was lent.
        (Ty::Ref(t, true), Position::Result | Position::Variable)
            if !matches!(*t, Ty::Ref(..) | Ty::Slice(..) | Ty::Unit | Ty::Arr(..)) =>
        {
            misplaced(*t, Position::Stored)
        }
        (Ty::Ref(..) | Ty::Slice(..), _) => {
            let what = match at {
                Position::Result => "a function cannot return a borrow; return the value itself, made with `clone` if need be, or a position",
                Position::Variable => "a borrow can only be a parameter; declare the value itself here",
                _ => "a borrow can only be a parameter; store the value itself here",
            };
            Some((format!("`{}`: {what}", ty.name()), None))
        }
        (Ty::Unit, Position::Result) => None,
        (Ty::Unit, _) => Some(("a value of type `unit` holds nothing".to_string(), None)),
        (Ty::Vec(e), _) => misplaced(*e, Position::Stored),
        (Ty::Dyn(_, args), _) => args.iter().find_map(|t| misplaced(*t, Position::Stored)),
        (Ty::Named("iter", [inner]), Position::Result) => misplaced(*inner, Position::Stored),
        (Ty::Named("iter", _), _) => Some((
            "what gives its values one by one is known by its type only as the result of a function; a parameter takes a `vec`, and a field the type that has the function `next`".to_string(),
            None,
        )),
        (Ty::Named(name, args), _) => {
            // `option<&mut T>`, `result<(i64, &mut T), string>`
            let hands_on = matches!(name, "option" | "result") || is_tuple(name);
            let inside = match at {
                Position::Result | Position::Variable if hands_on => at,
                // `fn show(first: Option<&T>)`, where there is no copy of a `T`.
                Position::Parameter if hands_on => Position::Variable,
                _ => Position::Stored,
            };
            args.iter()
                .filter(|t| **t != Ty::Unit || is_tuple(name))
                .find_map(|t| misplaced(*t, inside))
        }
        (Ty::Fn(params, ret), _) => params
            .iter()
            .find_map(|t| misplaced(*t, Position::Parameter))
            .or_else(|| misplaced(*ret, Position::Result)),
        _ => None,
    }
}

/// Whether there can be a value of the declared type `name` at all. There is none
/// when making one always takes another one first.
pub(super) fn can_be_made(sigs: &Signatures, name: &str) -> bool {
    // A type that needs itself on the way there is no help in making it, so the
    // types on the way count as impossible.
    fn made(sigs: &Signatures, ty: Ty, way: &mut Vec<Ty>, known: &mut HashSet<Ty>) -> bool {
        let Ty::Named(name, args) = ty else {
            return true;
        };
        if known.contains(&ty) || way.len() > 64 {
            return true;
        }
        let Some(def) = sigs.type_def(name) else {
            return true;
        };
        if way.contains(&ty) {
            return false;
        }
        way.push(ty);
        let mut slots_made = |m: &Member| {
            m.slots
                .iter()
                .all(|s| made(sigs, sigs.filled(s.ty, &def.generics, args), way, known))
        };
        let is_made = if def.is_enum {
            def.members.is_empty() || def.members.iter().any(&mut slots_made)
        } else {
            def.members.iter().all(&mut slots_made)
        };
        way.pop();
        if is_made {
            known.insert(ty);
        }
        is_made
    }
    let generics = sigs.type_def(name).map_or(&[][..], |d| &d.generics);
    let args: Vec<Ty> = generics.iter().map(|g| Ty::Param(g)).collect();
    let ty = Ty::with_args(intern(name), &args);
    made(sigs, ty, &mut Vec::new(), &mut HashSet::new())
}
