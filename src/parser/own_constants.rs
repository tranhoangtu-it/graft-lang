//! Constants that belong to a type with type parameters and have to do with them, as in
//! `impl<const F: u32> Fixed<F> { const ONE: Self = Fixed(1 << F); }`. Each `Fixed<8>` has one of
//! its own, so such a constant has the type parameters itself: `static Fixed::ONE<const F: u32>:
//! Fixed<F> = ..;`, and who asks for it can say which one is meant: `Fixed::ONE::<8>`.

use std::collections::HashSet;

use crate::ast::{is_static, Kind, Node};
use crate::lexer::{Token, T};
use crate::types::Ty;

use super::exprs::typed;
use super::items::owner_name;
use super::traits::closing;
use super::Parser;

/// The type parameters between the `<` at `open` and its `>`, and where that is.
fn names_between(toks: &[Token], open: usize) -> (Vec<&str>, usize) {
    let (mut depth, mut is_start, mut names) = (0, false, Vec::new());
    for (i, t) in toks.iter().enumerate().skip(open) {
        match &t.t {
            T::Lt | T::LParen | T::LBracket => {
                depth += 1;
                is_start = depth == 1;
            }
            T::Gt | T::RParen | T::RBracket => depth -= 1,
            T::Shr => depth -= 2,
            T::Comma if depth == 1 => is_start = true,
            T::Ident(name) if is_start => {
                names.push(name.as_str());
                is_start = false;
            }
            T::LBrace | T::Semi | T::Eof => return (names, i),
            _ => {}
        }
        if depth <= 0 {
            return (names, i);
        }
    }
    (names, toks.len())
}

/// The constants of the file that have to do with the type parameters of their type, by their
/// names: `Fixed::ONE`.
fn with_types(toks: &[Token], constants: &[usize]) -> HashSet<String> {
    let mut found = HashSet::new();
    for &at in constants {
        // As the canonical text has it.
        if let (Some(T::Ident(name)), Some(T::Lt)) = (
            toks.get(at + 1).map(|t| &t.t),
            toks.get(at + 2).map(|t| &t.t),
        ) {
            found.insert(name.clone());
        }
    }
    for (i, pair) in toks.windows(2).enumerate() {
        if !matches!(&pair[0].t, T::Ident(w) if w == "impl") || pair[1].t != T::Lt {
            continue;
        }
        let (names, end) = names_between(toks, i + 1);
        let Some(open) = (end..toks.len()).find(|k| toks[*k].t == T::LBrace) else {
            continue;
        };
        let close = closing(toks, open);
        let inside = constants.iter().copied();
        let inside: Vec<usize> = inside.filter(|at| (open..close).contains(at)).collect();
        if names.is_empty() || inside.is_empty() {
            continue;
        }
        let head = &toks[end + 1..open];
        let of = head
            .iter()
            .position(|t| t.t == T::For)
            .map_or(0, |at| at + 1);
        let of = head[of..].iter().find_map(|t| match &t.t {
            T::Ident(name) => Some(name.as_str()),
            _ => None,
        });
        let Some(of) = of else {
            continue;
        };
        // One of them can be made of another.
        for _ in 0..2 {
            for &at in &inside {
                let Some(T::Ident(name)) = toks.get(at + 1).map(|t| &t.t) else {
                    continue;
                };
                let value = toks[at + 2..close].iter().take_while(|t| t.t != T::Semi);
                let has_to_do = |t: &Token| {
                    let T::Ident(word) = &t.t else {
                        return false;
                    };
                    let known = |own: &str| found.contains(&format!("{of}::{own}"));
                    match word.split_once("::") {
                        Some(("Self", own)) => {
                            let own = own.split('.').next().unwrap_or(own);
                            own.starts_with(char::is_lowercase) || known(own)
                        }
                        Some((first, _)) => names.contains(&first),
                        None => word == "Self" || names.contains(&word.as_str()),
                    }
                };
                if value.clone().any(has_to_do) {
                    found.insert(format!("{of}::{name}"));
                }
            }
        }
    }
    found
}

/// Whether the value of a constant names one of `statics`.
fn asks_for(n: &Node, statics: &HashSet<String>) -> bool {
    let of = n.val.split(['.', '<']).next().unwrap_or(&n.val);
    n.kind == Kind::Var && statics.contains(of.trim_end_matches("::"))
        || n.kids.iter().any(|k| asks_for(k, statics))
}

/// What is made of a value that a function works out has to be worked out in the same way:
/// `const DOUBLE: u64 = 2 * SQUARE;`
pub(super) fn follow(items: &mut [Node]) {
    let mut statics: HashSet<String> = items
        .iter()
        .filter(|i| is_static(i))
        .map(|i| i.val.clone())
        .collect();
    let mut count = 0;
    while statics.len() > count {
        count = statics.len();
        for item in items.iter_mut().filter(|i| i.kind == Kind::Const) {
            if item.kids.get(1).is_some_and(|v| asks_for(v, &statics))
                && super::statics::as_static(item)
            {
                super::settle::settle_blocks(item);
                statics.insert(item.val.clone());
            }
        }
    }
}

impl Parser {
    pub(super) fn read_constants(&mut self, constants: &[usize]) {
        if constants.is_empty() {
            return;
        }
        self.with_types = with_types(&self.toks, constants);
    }

    /// The type parameters of the constant `name` that is read inside of an `impl`, if it has to
    /// do with them.
    pub(super) fn types_of_constant(&self, name: &str) -> Vec<Node> {
        let Some((Ty::Named(of, _), generics)) = &self.of_type else {
            return Vec::new();
        };
        let of = crate::defs::last_part(of);
        match self.with_types.contains(&format!("{of}::{name}")) {
            true => generics.clone(),
            false => Vec::new(),
        }
    }

    /// `Fixed::ONE::<8>` for `Fixed::<8>::ONE`, and `Fixed::ONE::<F>` for `Self::ONE`. The types
    /// of a constant that has none say nothing.
    pub(super) fn constant_of_type(
        &self,
        name: &str,
        types: &[Ty],
        of_self: bool,
    ) -> Option<String> {
        if self.with_types.is_empty() {
            return None;
        }
        let (whole, fields) = match name.split_once('.') {
            Some((whole, fields)) => (whole, Some(fields)),
            None => (name, None),
        };
        self.with_types.contains(whole).then_some(())?;
        let own;
        let types = match (types, &self.of_type) {
            ([], Some((Ty::Named(of, _), generics))) if of_self => {
                let is_of_it = whole
                    .rsplit_once("::")
                    .is_some_and(|(o, _)| owner_name(of) == o);
                is_of_it.then_some(())?;
                own = generics
                    .iter()
                    .map(|g| Ty::named(&g.val))
                    .collect::<Vec<_>>();
                &own[..]
            }
            ([], _) => return None,
            (types, _) => types,
        };
        let name = typed(whole, types);
        Some(match fields {
            Some(fields) => format!("{name}.{fields}"),
            None => name,
        })
    }
}
