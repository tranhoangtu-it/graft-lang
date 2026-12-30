//! `list.flat_map(|x| x.parse::<i32>().ok())`: what the function gives is an `Option` or a
//! `Result` instead of a list. Of those that have a value the value is taken, which is what
//! `filter_map` does.

use crate::ast::{Kind, Node};

use super::habits::{call, without_option};

/// What is there or not, going by what the value is written as.
#[derive(Clone, Copy, PartialEq)]
enum Gives {
    Option,
    Result,
}

/// The functions of Rust that give an `Option`. Those that give an element of a chain have names
/// of their own here, which `without_option` knows.
const OPTIONS: [&str; 23] = [
    ".ok",
    ".err",
    ".to_digit",
    ".strip_prefix",
    ".strip_suffix",
    ".then",
    ".then_some",
    ".first",
    ".last",
    ".get",
    ".find",
    ".find_map",
    ".position",
    ".rposition",
    ".split_once",
    ".rsplit_once",
    ".pop",
    ".next",
    ".nth",
    ".max",
    ".min",
    ".max_by_key",
    ".min_by_key",
];

/// Functions of a character that give several, one by one, and here a text.
const TEXTS: [&str; 3] = [".escape_default", ".escape_unicode", ".escape_debug"];
/// Functions that give what they are called on with another value in it.
const SAME: [&str; 8] = [
    ".copied",
    ".cloned",
    ".map",
    ".and_then",
    ".or_else",
    ".or",
    ".filter",
    ".map_err",
];

/// Whether it makes a difference here if a type of the program has a function of this name.
pub(super) fn looks_at(name: &str) -> bool {
    let is_one = |known: &[&str]| known.iter().any(|f| f[1..] == *name);
    matches!(name, "pad" | "parse" | "try_into")
        || name.starts_with("checked_")
        || name.starts_with("try_")
        || is_one(&OPTIONS)
        || is_one(&SAME)
        || is_one(&TEXTS)
}

/// `is_own` says whether a type of the program has a function of this name.
fn gives(n: &Node, is_own: &dyn Fn(&str) -> bool) -> Option<Gives> {
    let gives = |n: &Node| gives(n, is_own);
    match (n.kind, n.val.as_str()) {
        (Kind::Call, name) if name.strip_prefix('.').is_some_and(is_own) => None,
        (Kind::Block, _) => gives(n.kids.last()?),
        (Kind::If, _) => n.kids.get(1..)?.iter().find_map(gives),
        (Kind::Match, _) => n
            .kids
            .get(1..)?
            .iter()
            .find_map(|arm| gives(arm.kids.last()?)),
        (Kind::Var, "none") | (Kind::Call, "some") => Some(Gives::Option),
        (Kind::Call, "ok" | "err" | ".parse" | ".try_into") => Some(Gives::Result),
        (Kind::Call, name) if name.starts_with(".try_") && n.kids.len() == 1 => Some(Gives::Result),
        (Kind::Call, name) if name.ends_with("::parsed") || is_tried(name) => Some(Gives::Result),
        (Kind::Call, name) if SAME.contains(&name) => gives(&n.kids[0]),
        (Kind::Call, name) if OPTIONS.contains(&name) || name.starts_with(".checked_") => {
            Some(Gives::Option)
        }
        (Kind::Call, _) if without_option(n).is_some() => Some(Gives::Option),
        _ => None,
    }
}

/// `u8::try_from`, of a kind of number.
fn is_tried(name: &str) -> bool {
    let of = name.strip_suffix("::try_from");
    of.is_some_and(|of| of.starts_with(|c: char| c.is_ascii_lowercase()))
}
/// The arguments of a function that goes through values, with a list of what is there if the
/// first of them is an `Option`, as far as that can be seen.
pub(super) fn one_or_none(mut args: Vec<Node>, is_own: &dyn Fn(&str) -> bool) -> Vec<Node> {
    if gives(&args[0], is_own) == Some(Gives::Option) {
        let value = args.remove(0);
        let span = value.span;
        args.insert(0, call(".to_vec", vec![value]).at(span));
    }
    args
}

/// The same value where it is a `Result`, as an `Option`.
fn without_error(mut n: Node) -> Node {
    match n.kind {
        Kind::Block => {
            let last = n.kids.pop().map(without_error);
            n.kids.extend(last);
        }
        Kind::If => {
            let rest = n.kids.split_off(1);
            n.kids.extend(rest.into_iter().map(without_error));
        }
        Kind::Match => {
            for arm in &mut n.kids[1..] {
                let last = arm.kids.pop().map(without_error);
                arm.kids.extend(last);
            }
        }
        _ => return call(".ok", vec![n]),
    }
    n
}

/// The function that a `flat_map` is here, with its arguments: `filter_map` if what it calls
/// gives an `Option` or a `Result`, as far as that can be seen.
pub(super) fn of_options(
    mut args: Vec<Node>,
    is_own: &dyn Fn(&str) -> bool,
) -> (&'static str, Vec<Node>) {
    let function = args.get(1).filter(|f| f.kind == Kind::Lambda);
    // `|x| x`
    let gives_itself = |f: &Node| match &f.kids[..] {
        [one, body] => matches!(&body.kids[..], [x] if x.kind == Kind::Var && x.val == one.val),
        _ => false,
    };
    if function.is_some_and(gives_itself) {
        args.truncate(1);
        return ("flatten", args);
    }
    let Some(body) = function.and_then(|f| f.kids.last()) else {
        return ("flat_map", args);
    };
    let found = gives(body, is_own);
    let last = body.kids.last();
    let is_text = |n: &Node| n.kind == Kind::Call && TEXTS.contains(&n.val.as_str());
    if last.is_some_and(|n| is_text(n) && !is_own(&n.val[1..])) {
        let body = args[1].kids.last_mut();
        if let Some((body, text)) = body.and_then(|b| b.kids.pop().map(|text| (b, text))) {
            let span = text.span;
            body.kids.push(call(".chars", vec![text]).at(span));
        }
    }
    match found {
        None => return ("flat_map", args),
        Some(Gives::Option) => {}
        Some(Gives::Result) => {
            let body = args[1].kids.pop().map(without_error);
            args[1].kids.extend(body);
        }
    }
    ("filter_map", args)
}
