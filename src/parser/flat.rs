//! `list.flat_map(|x| x.parse::<i32>().ok())`: what the function gives is an `Option` or a
//! `Result` instead of a list. Of those that have a value the value is taken, which is what
//! `filter_map` does.

use crate::ast::{Kind, Node};

use super::habits::call;

/// What is there or not, going by what the value is written as.
#[derive(Clone, Copy, PartialEq)]
enum Gives {
    Option,
    Result,
}

/// The functions of Rust that give an `Option` whatever they are called on, but for a type of the
/// program, where the checker finds that there is no `Option`.
const OPTIONS: [&str; 15] = [
    ".ok",
    ".err",
    ".get",
    ".first",
    ".last",
    ".find",
    ".find_map",
    ".position",
    ".to_digit",
    ".strip_prefix",
    ".strip_suffix",
    ".split_once",
    ".then",
    ".then_some",
    ".pop",
];

/// Functions that give what they are called on with another value in it.
const SAME: [&str; 6] = [
    ".map",
    ".and_then",
    ".or_else",
    ".or",
    ".filter",
    ".map_err",
];

fn gives(n: &Node) -> Option<Gives> {
    match (n.kind, n.val.as_str()) {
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
        (Kind::Call, name) if name.ends_with("::parsed") => Some(Gives::Result),
        (Kind::Call, name) if SAME.contains(&name) => gives(&n.kids[0]),
        (Kind::Call, name) if OPTIONS.contains(&name) || name.starts_with(".checked_") => {
            Some(Gives::Option)
        }
        _ => None,
    }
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

/// The arguments of `filter_map` for those of a `flat_map` whose function gives an `Option` or a
/// `Result`, as far as that can be seen.
pub(super) fn of_options(mut args: Vec<Node>) -> Result<Vec<Node>, Vec<Node>> {
    let function = args.get(1).filter(|f| f.kind == Kind::Lambda);
    match function.and_then(|f| gives(f.kids.last()?)) {
        None => return Err(args),
        Some(Gives::Option) => {}
        Some(Gives::Result) => {
            let body = args[1].kids.pop().map(without_error);
            args[1].kids.extend(body);
        }
    }
    Ok(args)
}
