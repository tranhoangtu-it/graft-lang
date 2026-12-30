//! `fn main() -> ExitCode`: a program here starts with a `main` that gives nothing, so that one
//! calls the function that the program has and ends with the number it gives.

use crate::ast::{Kind, Node};
use crate::defs::last_part;

use super::habits::call;

/// What the function that gives the number is called.
const GIVES: &str = "main_exit_code";

/// Puts a `main` that gives nothing beside one that gives an `ExitCode`.
pub(super) fn started(items: &mut Vec<Node>) {
    let gives_code =
        |f: &Node| f.kind == Kind::Fn && f.val == "main" && last_part(&f.kids[1].val) == "ExitCode";
    let Some(own) = items.iter_mut().find(|f| gives_code(f)) else {
        return;
    };
    let span = own.span;
    own.val = GIVES.to_string();
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let number = new(Kind::Field, "number", vec![call(GIVES, vec![]).at(span)]);
    let exit = new(
        Kind::ExprStmt,
        "",
        vec![call("exit", vec![number]).at(span)],
    );
    let unit = new(Kind::Type, "unit", vec![]);
    unit.ty.set(crate::types::Ty::Unit);
    let parts = vec![
        new(Kind::Params, "", vec![]),
        unit,
        new(Kind::Effects, "", vec![]),
        new(Kind::Block, "", vec![exit]),
    ];
    let mut main = new(Kind::Fn, "main", parts);
    super::settle(&mut main);
    items.push(main);
}
