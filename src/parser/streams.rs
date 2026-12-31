//! How a program in Rust names what it reads from and writes to: `R: BufRead`, `impl Write`,
//! `Box<dyn Write>`, and `impl Write for` a type of its own.

use crate::ast::{Kind, Node};
use crate::lexer::{Token, T};
use crate::streams::{BUF_READ, READ, WRITE};
use crate::types::Ty;

use super::Parser;

/// What the tokens of a file say about the traits of `std::io`.
#[derive(Default)]
pub(super) struct Streams {
    /// `Write` alone is the one of `std::fmt`, for texts.
    pub(super) is_text: bool,
    /// The file has a writer of its own, whose errors `?` passes on.
    pub(super) has_own: bool,

    /// It has a reader of its own, which `BufReader::new` keeps what it read ahead for.
    pub(super) has_reader: bool,
    /// It asks an error for its kind.
    pub(super) asks_kind: bool,
}

pub(super) fn look(toks: &[Token]) -> Streams {
    let mut found = Streams::default();
    let mut of_io = false;
    // The path before the `{` of `use std::fmt::{self, Write};`.
    let mut group = None;
    let mut in_use = false;
    for (i, t) in toks.iter().enumerate() {
        let T::Ident(word) = &t.t else {
            match t.t {
                T::Semi => (in_use, group) = (false, None),
                T::LBrace if in_use => group = i.checked_sub(3).map(|at| &toks[at].t),
                _ => {}
            }
            continue;
        };
        if word == "use" {
            in_use = true;
            continue;
        }
        let last = word.rsplit("::").next().unwrap_or(word);
        found.asks_kind |= last == "kind" || last.ends_with(".kind");
        if !matches!(last, "Write" | "Read") {
            continue;
        }
        let next = toks.get(i + 1).map(|t| &t.t);
        if in_use {
            let from = match group {
                Some(T::Ident(path)) if !word.contains("::") => path,
                _ => word,
            };
            let is_named = !matches!(next, Some(T::Ident(w)) if w == "as");
            found.is_text |= last == "Write" && is_named && from.contains("fmt");
            of_io |= last == "Write" && from.contains("io");
        } else if next == Some(&T::For) && !word.contains("fmt") {
            found.has_own |= last == "Write";
            found.has_reader |= last == "Read";
        }
    }
    found.is_text &= !of_io;
    found.has_own &= !found.is_text;
    found
}

/// Makes a function that ends with `writeln!(out, ..)` give what became of it, where that is
/// what the function says it gives.
pub(super) fn gives_outcome(n: &mut Node, is_last: bool) {
    let last = n.kids.len().saturating_sub(1);
    match n.kind {
        Kind::Lambda => {}
        Kind::Return => n.kids.iter_mut().for_each(|k| gives_outcome(k, true)),
        // `v.iter().try_for_each(|x| writeln!(out, "{x}"))`, which was read as a `for_each`.
        Kind::Call if is_last && n.val == ".for_each" && super::habits::writes(n) => {
            n.val = ".try_for_each".to_string();
            if let Some(body) = n.kids.last_mut().and_then(|f| f.kids.last_mut()) {
                says_so(body);
            }
        }
        Kind::Call if is_last => {
            if n.val == ".push" && n.kids.len() == 2 && n.kids[1].kind == Kind::Char {
                // `out.write_char('>')`
                let text = Node::new(Kind::Call, "to_string", vec![n.kids[1].clone()]);
                n.kids[1] = text.at(n.span);
                n.val = ".write_formatted".to_string();
                return;
            }
            let known = match n.val.as_str() {
                ".write_text" => ".write_formatted",
                ".write_line" => ".write_formatted_line",
                ".flush" => ".flush_all",
                _ => return,
            };
            n.val = known.to_string();
        }
        Kind::If | Kind::Match => {
            let from = usize::from(n.kind == Kind::If);
            for (i, k) in n.kids.iter_mut().enumerate() {
                gives_outcome(k, is_last && i >= from);
            }
        }
        // What an arm or a block ends with is what it gives.
        Kind::Arm | Kind::Block => {
            for (i, k) in n.kids.iter_mut().enumerate() {
                gives_outcome(k, is_last && i == last);
            }
        }
        _ => n.kids.iter_mut().for_each(|k| gives_outcome(k, false)),
    }
}

/// Makes a block that only writes give what became of it, whatever way it takes.
fn says_so(block: &mut Node) {
    let span = block.span;
    let done = || Node::new(Kind::Call, "ok", vec![]).at(span);
    match block.kids.last_mut() {
        Some(last) if matches!(last.kind, Kind::If | Kind::Match) => {
            for way in &mut last.kids[1..] {
                match way.kind {
                    Kind::Arm => way.kids.last_mut().into_iter().for_each(says_so),
                    _ => says_so(way),
                }
            }
        }
        Some(last) if last.kind == Kind::ExprStmt && super::habits::writes(&last.kids[0]) => {
            let mut value = last.kids.swap_remove(0);
            gives_outcome(&mut value, true);
            *last = value;
        }
        _ => block.kids.push(done()),
    }
}

/// Whether a bound is one of these traits.
fn is_stream(bound: &Node) -> bool {
    matches!(bound.ty.get(), Some(WRITE | READ | BUF_READ))
}

/// Whether the variable is given away in `n`, and not only read from or written to.
fn is_given_away(n: &Node, name: &str) -> bool {
    let is_it = |k: &Node| k.kind == Kind::Var && k.val == name;
    match n.kind {
        Kind::Ref if is_it(&n.kids[0]) => false,
        Kind::Call if n.val.starts_with('.') && n.val != ".buffered" => {
            let mut kids = n.kids.iter();
            let first = kids.next();
            let of_first = first.is_some_and(|k| !is_it(k) && is_given_away(k, name));
            of_first || kids.any(|k| is_given_away(k, name))
        }
        _ => is_it(n) || n.kids.iter().any(|k| is_given_away(k, name)),
    }
}

impl Parser {
    /// The trait of `std::io` that a path in a bound or after `dyn` names.
    pub(super) fn stream_trait(&self, name: &str) -> Option<Ty> {
        match name {
            "Write" => Some(WRITE),
            "Read" => Some(READ),
            "BufRead" => Some(BUF_READ),
            _ => None,
        }
    }

    /// `out: W` for something that is written to becomes `out: &mut W`, unless the function
    /// keeps it. In Rust a caller can hand over a value or a `&mut` to one, which is no type
    /// that a `W` stands for here.
    pub(super) fn lend_streams(params: &mut Node, generics: Option<&Node>, body: &Node) {
        let bound = |name: &str| {
            let mut all = generics.into_iter().flat_map(|g| &g.kids);
            all.any(|g| g.val == name && g.kids.iter().any(is_stream))
        };
        // The types of a function of the library are read without what it does.
        if body.kids.is_empty() {
            return;
        }
        for p in &mut params.kids {
            let Some(ty @ Ty::Named(name, [])) = p.kids[0].ty.get() else {
                continue;
            };
            if bound(name) && !is_given_away(body, &p.val) {
                let lent = Ty::Ref(ty.leak(), true);
                p.kids[0].val = lent.name();
                p.kids[0].ty.set(lent);
                p.kind = Kind::Param;
            }
        }
    }

    /// What some functions of `std::io` are in a file with readers of its own, and errors that a
    /// program makes itself. `Err` with the arguments for any other.
    pub(super) fn stream_function(
        &self,
        name: &str,
        mut args: Vec<Node>,
    ) -> Result<Node, Vec<Node>> {
        let new = |name: &str, args| Node::new(Kind::Call, name, args);
        let mut parts = name.rsplit("::");
        let (last, owner) = (parts.next(), parts.next());
        let is_bytes = |n: &Node| {
            let mut n = n;
            while matches!(n.kind, Kind::Ref | Kind::Index) {
                n = &n.kids[0];
            }
            n.kind == Kind::Call && n.val == ".bytes"
        };
        match (owner, last, args.len()) {
            (Some("BufReader"), Some("new"), 1) if is_bytes(&args[0]) => {
                let bytes = super::habits::looked_at(args.remove(0));
                Ok(new("Cursor::new", vec![bytes]))
            }
            (Some("BufReader"), Some("new" | "with_capacity"), count)
                if self.streams.has_reader && count > 0 =>
            {
                Ok(new("ReadAhead::new", args.split_off(count - 1)))
            }
            (Some("Cursor"), Some("new"), 1) => Ok(new("Cursor::new", args)),
            // An error is its text here.
            (Some("Error"), Some("new"), 2) if args[0].val.contains("ErrorKind::") => {
                let is_told = !args[0].val.ends_with("ErrorKind::Other") && self.streams.asks_kind;
                match is_told {
                    true => Err(args),
                    false => Ok(new("to_string", args.split_off(1))),
                }
            }
            (Some("Error"), Some("other"), 1) if name.contains("io::") => {
                Ok(new("to_string", args))
            }
            _ => Err(args),
        }
    }

    /// Notes that lines can be asked of the parameter or the variable `name`, one by one.
    pub(super) fn note_reader(&mut self, name: &str, ty: Option<Ty>, generics: &[Node]) {
        let is_one = |ty: Ty| match ty.target() {
            BUF_READ => true,
            Ty::Named(of, []) => {
                let mut all = generics.iter().filter(|g| g.val == of);
                all.any(|g| g.kids.iter().any(|b| b.ty.get() == Some(BUF_READ)))
            }
            _ => false,
        };
        if ty.is_some_and(is_one) {
            self.readers.insert(name.to_string());
        }
    }
}
