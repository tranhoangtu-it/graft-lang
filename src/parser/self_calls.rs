//! Calls of `self.sin()` in a function that a trait has a body for. Each type gets that body as
//! its own, and there it means what it meant in the trait: the `sin` that the trait asks for, also
//! for an `f64`, which has one by itself. So the call names the trait then: `Float::sin(self)`.

use std::collections::{HashMap, HashSet};

use crate::ast::{Kind, Node};
use crate::defs::last_part;
use crate::inherent::by_itself;
use crate::lexer::{Token, T};
use crate::traits::SELF;
use crate::types::Ty;

use super::handles::is_star;
use super::items::owner_name;
use super::several::for_trait;
use super::traits::Given;
use super::Parser;

/// A function that a trait asks for, whether it has a body for it or not.
#[derive(Clone)]
pub(super) struct Asked {
    pub(super) name: String,
    /// `-> Self`
    gives_self: bool,
}

fn is_self(t: &Token) -> bool {
    matches!(&t.t, T::Ident(w) if w == SELF)
}

/// The functions between the braces of a trait.
pub(super) fn asked_in(toks: &[Token]) -> Vec<Asked> {
    let mut asked = Vec::new();
    let mut depth = 0;
    for (i, t) in toks.iter().enumerate() {
        match t.t {
            T::LBrace => depth += 1,
            T::RBrace => depth -= 1,
            T::Fn if depth == 0 => {
                let Some(T::Ident(name)) = toks.get(i + 1).map(|t| &t.t) else {
                    continue;
                };
                let head = toks[i..].iter();
                let head: Vec<&Token> = head
                    .take_while(|t| !matches!(t.t, T::Semi | T::LBrace))
                    .collect();
                let mut open = 0;
                let gives_self = head.windows(2).any(|w| {
                    open += i32::from(w[0].t == T::LParen) - i32::from(w[0].t == T::RParen);
                    open == 0 && w[0].t == T::Arrow && is_self(w[1])
                });
                asked.push(Asked {
                    name: name.clone(),
                    gives_self,
                });
            }
            _ => {}
        }
    }
    asked
}

/// The names that a function says are of the type `Self`: `other: Self`, `other: &Self`.
pub(super) fn typed_self(toks: &[Token]) -> Vec<String> {
    let typed = |(i, t): (usize, &Token)| {
        let T::Ident(name) = &t.t else {
            return None;
        };
        let mut rest = toks[i + 1..].iter();
        let is_typed = rest.next().is_some_and(|t| t.t == T::Colon)
            && rest.find(|t| t.t != T::Amp).is_some_and(is_self);
        is_typed.then(|| name.clone())
    };
    toks.iter().enumerate().filter_map(typed).collect()
}

impl Parser {
    /// Whether the star in `(*x).name()` says something: a trait asks for a function `name`, and
    /// a number has one by itself. `n` is `x`, with or without its star.
    pub(super) fn star_counts(&self, n: &Node) -> bool {
        let at = |i: usize| self.toks.get(self.pos + i).map(|t| &t.t);
        let from = usize::from(at(0) == Some(&T::RParen));
        let (Some(T::Dot), Some(T::Ident(name))) = (at(from), at(from + 1)) else {
            return false;
        };
        let is_var = n.kind == Kind::Var || is_star(n) && n.kids[0].kind == Kind::Var;
        is_var && self.beside.of_numbers.iter().any(|f| f == name)
    }
}

/// The body of a function of a trait, as it is read for one type.
struct Body<'a> {
    ty: Ty,
    of: &'a str,
    traits: &'a HashMap<String, Given>,
    /// What the types of the file have more than once.
    several: &'a HashSet<(String, String)>,
    /// The variables that hold a value of the type `Self`.
    known: Vec<String>,
}

impl Body<'_> {
    /// The trait that asks for a function: the one the body is in, or one it can build on.
    fn asked(&self, name: &str) -> Option<(&str, &Asked)> {
        let find = |of: &str| self.traits.get(of)?.asks.iter().find(|a| a.name == name);
        if let Some(asked) = find(self.of) {
            return Some((self.of, asked));
        }
        let others = self.traits.keys().filter(|of| find(of).is_some()).min()?;
        Some((others, find(others)?))
    }

    /// Whether the type has several functions of a name.
    fn has_several(&self, name: &str) -> bool {
        let of = match self.ty {
            Ty::Named(ty, _) => last_part(ty),
            Ty::Vec(_) => "Vec",
            Ty::String => "String",
            _ => return false,
        };
        self.several.iter().any(|(ty, own)| own == name && ty == of)
    }

    /// Whether an expression has the type `Self`, as far as it says so.
    fn is_self(&self, n: &Node) -> bool {
        let first = || n.kids.first().is_some_and(|k| self.is_self(k));
        match n.kind {
            Kind::Var => n.val == "self" || self.known.contains(&n.val),
            Kind::Ref | Kind::Unary => first(),
            Kind::Binary => matches!(&*n.val, "+" | "-" | "*" | "/" | "%") && first(),
            Kind::Call => {
                let name = n.val.rsplit("::").next().unwrap_or_default();
                let name = name.trim_start_matches('.');
                let gives = |(_, a): (&str, &Asked)| a.gives_self;
                (name == "clone" || self.asked(name).is_some_and(gives)) && first()
            }
            _ => false,
        }
    }

    fn name_traits(&mut self, n: &mut Node) {
        for kid in &mut n.kids {
            self.name_traits(kid);
        }
        match n.kind {
            Kind::Let | Kind::LetMut => {
                self.known.retain(|name| *name != n.val);
                if n.kids.last().is_some_and(|value| self.is_self(value)) {
                    self.known.push(n.val.clone());
                }
            }
            // `Self::NAME` was read as `Dog::NAME`.
            Kind::Call | Kind::Var if n.val.contains("::") => {
                let (owner, name) = n.val.rsplit_once("::").unwrap_or_default();
                let is_own = matches!(self.ty, Ty::Named(ty, _) if owner_name(ty) == owner);
                let of = self
                    .traits
                    .get(self.of)
                    .map(|of| of.names().any(|n| n == name));
                if is_own && of == Some(true) && self.has_several(name) {
                    n.val = for_trait(owner, self.of, name);
                }
            }
            Kind::Call => {
                let Some(name) = n.val.strip_prefix('.') else {
                    return;
                };
                let hides = by_itself(self.ty, name, true).is_some() || self.has_several(name);
                if hides && n.kids.first().is_some_and(|k| self.is_self(k)) {
                    if let Some((of, _)) = self.asked(name) {
                        n.val = format!("{of}::{name}");
                    }
                }
            }
            _ => {}
        }
    }
}

/// Names the trait in the calls of `function`, which the trait `of` has a body for, as it is
/// read for the type `ty`. `known` are the names it says are of the type `Self`.
pub(super) fn name_traits(
    function: &mut Node,
    known: Vec<String>,
    ty: Ty,
    of: &str,
    traits: &HashMap<String, Given>,
    several: &HashSet<(String, String)>,
) {
    if !ty.is_scalar() && !ty.is_wide() && several.is_empty() {
        return;
    }
    let mut body = Body {
        ty,
        of,
        traits,
        several,
        known,
    };
    if let Some(block) = function.kids.get_mut(3) {
        body.name_traits(block);
    }
}
