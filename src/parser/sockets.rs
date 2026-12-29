//! How Rust writes to sockets and reads from them, in a file that uses them.
//!
//! What a socket gives comes one piece after the other and may never end, so a loop over
//! it must take a piece at a time. And writing to one fails in the ordinary course of
//! things, so what `write!` and `write_all` give there is looked at, not dropped as it is
//! for a text. A file without sockets is read as before.

use std::collections::HashSet;

use crate::ast::{Kind, Node, Span};
use crate::lexer::{Token, T};

use super::habits::call;

/// What a file with sockets says somewhere.
const TYPES: [&str; 3] = ["TcpStream", "TcpListener", "UdpSocket"];

/// Whether the file uses sockets, and the variables that it makes with `BufReader::new`.
pub(super) fn look(toks: &[Token]) -> (bool, HashSet<String>) {
    let is_socket = |word: &str| {
        word.split("::").any(|part| TYPES.contains(&part)) || word.starts_with("std::net")
    };
    let uses = toks
        .iter()
        .any(|t| matches!(&t.t, T::Ident(w) if is_socket(w)));
    let mut readers = HashSet::new();
    if !uses {
        return (false, readers);
    }
    for (i, t) in toks.iter().enumerate() {
        if t.t != T::Let {
            continue;
        }
        let at = |k: usize| toks.get(i + k).map(|t| &t.t);
        let name_at = if at(1) == Some(&T::Mut) { 2 } else { 1 };
        let Some(T::Ident(name)) = at(name_at) else {
            continue;
        };
        // The value follows the first `=`; a type before it has none.
        let value = (name_at + 1..name_at + 16).find(|k| at(*k) == Some(&T::Assign));
        if let Some(T::Ident(made)) = value.and_then(|k| at(k + 1)) {
            if made.ends_with("BufReader::new") || made.ends_with("BufReader::with_capacity") {
                readers.insert(name.clone());
            }
        }
    }
    (true, readers)
}

/// Whether `n` is what was written as a `BufReader`: one of those variables, or a borrow,
/// which is left of `BufReader::new(&stream)`.
fn is_reader(n: &Node, readers: &HashSet<String>) -> bool {
    n.kind == Kind::Ref || n.kind == Kind::Var && readers.contains(&n.val)
}

fn is_call(n: &Node, name: &str, count: usize) -> bool {
    n.kind == Kind::Call && n.val == name && n.kids.len() == count
}

/// What `receiver.name(args)` is in a file with sockets, if it is something of its own.
pub(super) fn method(
    name: &str,
    args: Vec<Node>,
    readers: &HashSet<String>,
) -> Result<Node, Vec<Node>> {
    let mut args = args;
    match (name, args.len()) {
        ("write_all", 2) if is_call(&args[1], ".bytes", 1) => {
            let text = args.swap_remove(1).kids;
            args.extend(text);
            Ok(call(".write_string", args))
        }
        ("write_all", 2) => Ok(call(".write_all", args)),
        // The borrow in `BufReader::new(&stream).lines()` is kept: it says that this is
        // a reader and no text.
        ("lines", 1) if args[0].kind == Kind::Ref => Ok(call(".lines", args)),
        // `reader.lines().next()`
        ("next", 1) if is_call(&args[0], ".lines", 1) && is_reader(&args[0].kids[0], readers) => {
            let reader = args.swap_remove(0).kids;
            Ok(call(".next_line", reader))
        }
        // `reader.lines().map(..).take_while(..)` stops at the first line that is not
        // wanted, without waiting for the ones after it.
        ("take_while", 2)
            if is_call(&args[0], ".map", 2)
                && is_call(&args[0].kids[0], ".lines", 1)
                && is_reader(&args[0].kids[0].kids[0], readers) =>
        {
            let wanted = args.pop().into_iter();
            let mut mapped = args.swap_remove(0).kids;
            let made = mapped.pop().into_iter();
            let mut all = mapped.swap_remove(0).kids;
            all.extend(made);
            all.extend(wanted);
            Ok(call(".lines_while", all))
        }
        _ => Err(args),
    }
}

/// What `write!` and `writeln!` call in a file with sockets.
pub(super) fn written(n: &mut Node) {
    match n.val.as_str() {
        ".write_text" => n.val = ".write_formatted".to_string(),
        ".write_line" => n.val = ".write_formatted_line".to_string(),
        _ => {}
    }
}

/// Whether what a loop goes through, up to its `{`, says `BufReader::new`. Only the
/// stream is left of that once it is read, so this is looked at before.
pub(super) fn says_reader(header: &[Token]) -> bool {
    header
        .iter()
        .take_while(|t| t.t != T::LBrace)
        .any(|t| matches!(&t.t, T::Ident(w) if w.ends_with("BufReader::new")))
}

/// What a loop over `items` takes a piece at a time: the call that gives the next one,
/// and how many there may be.
pub(super) fn pieces(
    items: &Node,
    readers: &HashSet<String>,
    made_here: bool,
) -> Option<(Node, Option<Node>)> {
    let next = |of: &Node, function: &str| {
        let receiver = super::habits::looked_at(of.clone());
        call(function, vec![receiver]).at(items.span)
    };
    if is_call(items, ".incoming", 1) {
        return Some((next(&items.kids[0], ".next_incoming"), None));
    }
    if is_call(items, ".take", 2) && is_call(&items.kids[0], ".incoming", 1) {
        let count = items.kids[1].clone();
        return Some((next(&items.kids[0].kids[0], ".next_incoming"), Some(count)));
    }
    if is_call(items, ".lines", 1) && (made_here || is_reader(&items.kids[0], readers)) {
        return Some((next(&items.kids[0], ".next_line"), None));
    }
    None
}

/// `while let some(name) = step { body }`, or the same at most `count` times.
pub(super) fn one_by_one(
    name: &str,
    step: Node,
    count: Option<Node>,
    body: Node,
    span: Span,
) -> Node {
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let bind = new(Kind::Bind, name, vec![]);
    let pattern = new(Kind::Pattern, "some", vec![bind]);
    let leave = new(Kind::Block, "", vec![new(Kind::Break, "", vec![])]);
    let any = new(Kind::Pattern, "_", vec![]);
    let arms = vec![
        step,
        new(Kind::Arm, "", vec![pattern, body]),
        new(Kind::Arm, "", vec![any, leave]),
    ];
    let inside = new(Kind::Block, "", vec![new(Kind::Match, "", arms)]);
    match count {
        Some(count) => {
            let from = new(Kind::Int, "0", vec![]);
            new(Kind::ForRange, "_", vec![from, count, inside])
        }
        None => {
            let always = new(Kind::Bool, "true", vec![]);
            new(Kind::While, "", vec![always, inside])
        }
    }
}
