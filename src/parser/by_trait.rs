//! Functions of Rust's traits that are called by the name of the trait, `Add::add(a, b)` and
//! `ToString::to_string(&n)`, or handed on by it: `.fold(ZERO, Add::add)`. They say what an
//! operator or a call with a dot says, and are read as that.

use crate::ast::{Kind, Node};
use crate::defs::last_part;
use crate::types::Ty;

use super::{habits, operators, Parser};

/// The modules of Rust that these traits are in.
const MODULES: [&str; 9] = [
    "ops", "string", "borrow", "clone", "cmp", "convert", "iter", "error", "hash",
];

/// What is said with a dot, by its trait, with how many values it takes.
const WITH_DOT: [(&str, &str, usize); 15] = [
    ("ToString", "to_string", 1),
    ("ToOwned", "to_owned", 1),
    ("Clone", "clone", 1),
    ("Into", "into", 1),
    ("AsRef", "as_ref", 1),
    ("Borrow", "borrow", 1),
    ("Deref", "deref", 1),
    ("Error", "source", 1),
    ("IntoIterator", "into_iter", 1),
    ("ExactSizeIterator", "len", 1),
    ("DoubleEndedIterator", "rev", 1),
    ("DoubleEndedIterator", "next_back", 1),
    ("Hasher", "finish", 1),
    ("Hash", "hash", 2),
    ("Extend", "extend", 2),
];

/// The operators that compare, by the functions of `PartialEq` and `PartialOrd`.
const COMPARED: [(&str, &str, &str); 6] = [
    ("PartialEq", "eq", "=="),
    ("PartialEq", "ne", "!="),
    ("PartialOrd", "lt", "<"),
    ("PartialOrd", "le", "<="),
    ("PartialOrd", "gt", ">"),
    ("PartialOrd", "ge", ">="),
];

/// What a function of a trait says here.
enum Said<'n> {
    /// An operator, with how many values it stands between or before.
    Operator(&'static str, usize),
    /// A call with a dot. How many values it takes is `None` where any number will do.
    WithDot(&'n str, Option<usize>),
}

/// The trait and its function in a path such as `std::ops::Add::add`.
fn parts(name: &str) -> Option<(&str, &str)> {
    let roots = ["std::", "core::", "alloc::"];
    let inside = roots.iter().find_map(|root| name.strip_prefix(root));
    let (path, function) = inside.unwrap_or(name).rsplit_once("::")?;
    let of = last_part(path);
    let module = path[..path.len() - of.len()].trim_end_matches("::");
    (module.is_empty() || MODULES.contains(&module)).then_some((of, function))
}

fn said(name: &str) -> Option<Said<'_>> {
    let (of, function) = parts(name)?;
    if let Some(sign) = operators::operator(of).filter(|_| of.to_lowercase() == function) {
        // `x[i]` is written in another way, and `a += b` is no value.
        let is_value = sign != "[]" && !of.ends_with("Assign");
        let count = if matches!(of, "Neg" | "Not") { 1 } else { 2 };
        return is_value.then_some(Said::Operator(sign, count));
    }
    let compared = COMPARED
        .iter()
        .find(|(by, f, _)| (*by, *f) == (of, function));
    if let Some((_, _, sign)) = compared {
        return Some(Said::Operator(sign, 2));
    }
    if of == "Iterator" {
        return Some(Said::WithDot(function, None));
    }
    let known = WITH_DOT
        .iter()
        .find(|(by, f, _)| (*by, *f) == (of, function));
    known.map(|(_, f, count)| Said::WithDot(f, Some(*count)))
}

/// The value that the function gives for its arguments.
fn value(said: &Said<'_>, args: Vec<Node>, types: &[Ty]) -> Node {
    match said {
        Said::Operator(sign, _) => {
            let mut sides = args.into_iter().map(habits::looked_at);
            match (sides.next(), sides.next()) {
                (Some(left), Some(right)) => {
                    Node::new(Kind::Binary, *sign, habits::sides(sign, left, right))
                }
                (only, _) => Node::new(Kind::Unary, *sign, only.into_iter().collect()),
            }
        }
        // An iterator gives an `Option` for `max` and the like, where a list has the element.
        Said::WithDot(function, None) => {
            let function = habits::of_rust(function, args.len()).to_string();
            habits::method(&function, args, types)
        }
        Said::WithDot(function, _) => habits::method(function, args, types),
    }
}

impl Parser {
    fn said_by_trait<'n>(&self, name: &'n str) -> Option<Said<'n>> {
        let (of, _) = parts(name)?;
        let is_own = self.beside.traits.iter().any(|t| t == of) || self.fields.contains_key(of);
        said(name).filter(|_| !is_own)
    }

    /// `Add::add(a, b)` as `a + b`, or the arguments as they were.
    pub(super) fn called_by_trait(
        &self,
        name: &str,
        args: Vec<Node>,
        types: &[Ty],
    ) -> Result<Node, Vec<Node>> {
        let Some(said) = self.said_by_trait(name) else {
            return Err(args);
        };
        // `Hash::hash(&self.id, state)`
        let args = match said {
            Said::WithDot("hash", _) => match self.of_hasher_or_range("hash", args) {
                Ok(told) => return Ok(told),
                Err(args) => args,
            },
            _ => args,
        };
        let fits = match said {
            Said::Operator(_, count) | Said::WithDot(_, Some(count)) => args.len() == count,
            Said::WithDot(_, None) => !args.is_empty(),
        };
        match fits {
            true => Ok(value(&said, args, types)),
            false => Err(args),
        }
    }

    /// The same as a function that is handed on: `|a, b| a + b`.
    pub(super) fn named_by_trait(&self, name: &str, types: &[Ty]) -> Option<Node> {
        let said = self.said_by_trait(name)?;
        let count = match said {
            Said::Operator(_, count) | Said::WithDot(_, Some(count)) => count,
            // One that takes a function besides is written as a lambda in Rust as well.
            Said::WithDot(_, None) => 1,
        };
        let names: &[&str] = if count == 1 { &["x"] } else { &["a", "b"] };
        Some(habits::function_of(names, |args| value(&said, args, types)))
    }
}
