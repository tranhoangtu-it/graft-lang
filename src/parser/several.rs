//! Functions of one name that a type has more than once: its own one and that of a trait, or
//! those of several traits. Those that are written for a trait are called `<Dog as Pet>::name`
//! then, as Rust has it, and `Dog::name` is the one of the type itself.

use std::collections::{HashMap, HashSet};

use crate::defs::last_part;
use crate::lexer::{Token, T};

use super::traits::{closing, Given};

/// The name of the function `own` that the type `owner` has for the trait `of`.
pub(super) fn for_trait(owner: &str, of: &str, own: &str) -> String {
    let inner = owner.trim_matches(['<', '>']);
    format!("<{inner} as {of}>::{own}")
}

/// The type and the name of `<shapes::Square as Named>::name`.
pub(super) fn of_item(full: &str) -> Option<(String, String)> {
    let (owner, own) = full.rsplit_once(">::")?;
    let (of, _) = owner[owner.rfind('<')? + 1..].split_once(" as ")?;
    Some((last_part(of).to_string(), own.to_string()))
}

/// The first name of a type, as in `&mut shapes::Square<T>`.
fn type_name(toks: &[Token]) -> Option<&str> {
    toks.iter().find_map(|t| match &t.t {
        T::Ident(w) => Some(last_part(w)),
        _ => None,
    })
}

/// How many tokens a list of types in `<..>` at the start of `toks` takes.
fn skipped(toks: &[Token]) -> usize {
    let mut open = 0;
    for (i, t) in toks.iter().enumerate() {
        match t.t {
            T::Lt => open += 1,
            T::Gt => open -= 1,
            T::Shr => open -= 2,
            _ => {}
        }
        if open <= 0 {
            return if i == 0 { 0 } else { i + 1 };
        }
    }
    toks.len()
}

/// The names of the functions and constants that stand between the braces that open at `open`.
pub(super) fn declared_in(toks: &[Token], open: usize) -> impl Iterator<Item = (&T, &str)> {
    let mut depth = 0;
    let inside = &toks[open..closing(toks, open)];
    inside.windows(2).filter_map(move |w| {
        match w[0].t {
            T::LBrace => depth += 1,
            T::RBrace => depth -= 1,
            _ => {}
        }
        match (&w[0].t, &w[1].t) {
            (kind @ (T::Fn | T::Const), T::Ident(name)) if depth == 1 => {
                Some((kind, name.as_str()))
            }
            _ => None,
        }
    })
}

/// The types of the file, each with the name of a function that more than one `impl` gives it.
pub(super) fn look(toks: &[Token], traits: &HashMap<String, Given>) -> HashSet<(String, String)> {
    // For each type and name what it was written for, with an empty name for the type itself.
    let mut found: HashMap<(&str, &str), Vec<&str>> = HashMap::new();
    let mut several = HashSet::new();
    let mut depth = 0;
    for (i, t) in toks.iter().enumerate() {
        match &t.t {
            T::LBrace => depth += 1,
            T::RBrace => depth -= 1,
            // `fn <Dog as Pet>::name(..)`, as it is called when it was read once.
            T::Fn | T::Const => {
                let word = |k: usize| match toks.get(i + k).map(|t| &t.t) {
                    Some(T::Ident(w)) => Some(w.as_str()),
                    _ => None,
                };
                let is_one = toks.get(i + 1).is_some_and(|t| t.t == T::Lt);
                if let (true, Some(of), Some("as"), Some(own)) = (is_one, word(2), word(3), word(8))
                {
                    several.insert((last_part(of).to_string(), own.to_string()));
                }
            }
            T::Ident(w) if w == "impl" && depth == 0 => {
                let head = i + 1 + skipped(&toks[i + 1..]);
                let Some(open) = (head..toks.len()).find(|k| toks[*k].t == T::LBrace) else {
                    break;
                };
                let head = &toks[head..open];
                let at = head.iter().position(|t| t.t == T::For);
                let of = at.and_then(|at| type_name(&head[..at]));
                let ty = type_name(&head[at.map_or(0, |at| at + 1)..]);
                // What a trait of the library asks for has a meaning of its own here.
                let given = of.map(|of| traits.get(of));
                let (Some(ty), None | Some(Some(_))) = (ty, given) else {
                    continue;
                };
                let by = of.unwrap_or_default();
                let asked = given.flatten().into_iter().flat_map(Given::names);
                let declared = declared_in(toks, open).map(|(_, name)| name);
                for name in declared.chain(asked) {
                    let all = found.entry((ty, name)).or_default();
                    if !all.contains(&by) {
                        all.push(by);
                    }
                }
            }
            _ => {}
        }
    }
    let more = found.into_iter().filter(|(_, by)| by.len() > 1);
    several.extend(more.map(|((ty, name), _)| (ty.to_string(), name.to_string())));
    several
}

/// The functions that a text calls by their trait, `<Dog as Pet>::name(&d)`.
pub(super) fn named_by_trait(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices(">::").filter_map(|(at, _)| {
        let from = text[..at].rfind('<')?;
        let rest = &text[at + 3..];
        let ends = |c: char| !c.is_ascii_alphanumeric() && c != '_';
        let name = &rest[..rest.find(ends).unwrap_or(rest.len())];
        text[from..at].contains(" as ").then_some(name)
    })
}
