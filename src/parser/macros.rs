//! The macros of Rust that programs call all the time, such as `println!`, and their arguments.

use super::handles::unstarred;
use super::{habits, Parser, R};
use crate::ast::{Kind, Node, Span};
use crate::defs::RESERVED_PREFIX;
use crate::lexer::T;
use crate::printer::print_snippet;
use crate::template::{self, Piece};

/// The function for `eprint!`, which does not end the line as `eprint` does.
const EPRINT: &str = "std::eprint_text";

/// The function that does what a macro of Rust does.
pub(super) fn macro_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "println" => "print",
        "eprintln" => "eprint",
        "format" => "format",
        "print" => "print_text",
        "eprint" => EPRINT,
        "panic" | "unreachable" | "todo" | "unimplemented" => "panic",
        "assert" | "debug_assert" | "assert_ne" => "assert",
        "assert_eq" | "debug_assert_eq" => "assert_eq",
        "write" => ".write_text",
        "writeln" => ".write_line",
        "dbg" => "dbg",
        _ => return None,
    })
}

/// `println!("{:?}", v.iter().max())` writes `Some(3)`, and `{}` the element. `elements` are the
/// places of the values that end in such a call.
fn show_options(args: &mut [Node], elements: &[Span]) {
    if elements.is_empty() {
        return;
    }
    let Some(at) = args.iter().position(|a| a.kind == Kind::Str) else {
        return;
    };
    let (texts, values) = args.split_at_mut(at + 1);
    let Ok(pieces) = template::parse(&texts[at].val) else {
        return;
    };
    let mut next = 0;
    for piece in pieces {
        let Piece::Value(spec) = piece else {
            continue;
        };
        next += spec.takes();
        let place = spec.at.map_or(next.checked_sub(1), |at| Some(at as usize));
        let value = place.and_then(|i| values.get_mut(i));
        if let Some(value) = value.filter(|v| elements.contains(&v.span)) {
            *value = match spec.quoted {
                true => habits::as_option(value.clone()),
                false => habits::as_element(value.clone()),
            };
        }
    }
}

/// What the call of a macro of Rust stands for.
fn called_macro(name: &str, mut args: Vec<Node>, elements: &[Span]) -> Node {
    let function = macro_name(name).unwrap_or(name);
    if name == "assert_ne" && args.len() > 1 {
        let right = args.remove(1);
        let left = args.remove(0);
        args.insert(0, Node::new(Kind::Binary, "!=", vec![left, right]));
    }
    if matches!(name, "write" | "writeln") && !args.is_empty() {
        // `&mut out`: it is the receiver.
        let to = match args.remove(0) {
            mut borrow if borrow.kind == Kind::Ref => borrow.kids.swap_remove(0),
            to => to,
        };
        template::take_names_out("format", &mut args);
        show_options(&mut args, elements);
        let text = match args.len() {
            0 => Node::new(Kind::Str, "", vec![]),
            1 => template::plain(args.swap_remove(0)),
            _ => Node::new(Kind::Call, "format", args),
        };
        return Node::new(Kind::Call, function, vec![to, text]);
    }
    if args.is_empty() && function == "panic" {
        args.push(Node::new(Kind::Str, name, vec![]));
    }
    template::take_names_out(function, &mut args);
    show_options(&mut args, elements);
    if matches!(function, "print_text" | EPRINT) {
        args = match args.len() {
            // Its braces are doubled as in every template.
            1 => vec![template::plain(args.swap_remove(0))],
            0 => args,
            _ => vec![Node::new(Kind::Call, "format", args)],
        };
    }
    Node::new(Kind::Call, function, args)
}

/// A value with a name, as in `println!("{n}", n = count())`.
struct Named {
    name: String,
    value: Node,
    is_used: bool,
}

/// Puts the named values where the template asks for them.
fn put_named(n: &mut Node, named: &mut [Named]) -> Result<(), String> {
    let name = n.val.strip_prefix(RESERVED_PREFIX);
    let wanted = name.filter(|_| n.kind == Kind::Var);
    if let Some(found) = wanted.and_then(|w| named.iter_mut().find(|a| a.name == w)) {
        // Working it out twice could do something twice.
        if found.is_used
            && !matches!(
                found.value.kind,
                Kind::Var
                    | Kind::Field
                    | Kind::Int
                    | Kind::Float
                    | Kind::Str
                    | Kind::Bool
                    | Kind::Char
            )
        {
            return Err(format!(
                "`{0}` is written twice; put it into a variable first: `let {0} = ..;`",
                found.name
            ));
        }
        found.is_used = true;
        *n = found.value.clone();
        return Ok(());
    }
    n.kids.iter_mut().try_for_each(|k| put_named(k, named))
}

/// `dbg!(a, b)`: each value goes through `dbg`, with its text.
fn looked_into(args: Vec<Node>) -> Option<Node> {
    let shown = args.into_iter().map(|a| {
        let (text, span) = (print_snippet(&a), a.span);
        let text = Node::new(Kind::Str, text, vec![]).at(span);
        Node::new(Kind::Call, "dbg", vec![a, text]).at(span)
    });
    let mut shown: Vec<Node> = shown.collect();
    match shown.len() {
        0 => None,
        1 => shown.pop(),
        _ => super::exprs::tuple(shown).ok(),
    }
}

impl Parser {
    /// The arguments of the macro `name` and what its call stands for, with where it ends.
    pub(super) fn called_macro(&mut self, name: &str) -> R<(Node, u32)> {
        let mut args = Vec::new();
        let mut named: Vec<Named> = Vec::new();
        let mut elements: Vec<Span> = Vec::new();
        // A text that is an argument by itself, as it is written.
        let mut template: Option<(usize, String)> = None;
        self.expect(T::LParen)?;
        let end = self.in_header(false, |p| {
            p.list(&T::RParen, |p| {
                if let (T::Ident(name), T::Assign) = (p.peek().clone(), p.peek2()) {
                    p.bump()?;
                    p.bump()?;
                    let value = unstarred(p.ranged()?);
                    named.push(Named {
                        name,
                        value,
                        is_used: false,
                    });
                    return Ok(());
                }
                if let (T::Str(text), T::Comma) = (p.peek(), p.peek2()) {
                    template.get_or_insert((args.len(), text.clone()));
                }
                let is_element = p.ends_in_element();
                let value = unstarred(p.ranged()?);
                if is_element {
                    elements.push(value.span);
                }
                args.push(value);
                Ok(())
            })
        })?;
        if name == "dbg" {
            return match looked_into(args) {
                Some(n) => self.without_iterators(n).map(|n| (n, end)),
                None => self.err("E0002", "`dbg!` takes a value to write".to_string()),
            };
        }
        if named.is_empty() {
            let mut before = self.worked_out_before(name, &mut args);
            let made = called_macro(name, args, &elements);
            let made = self.without_iterators(made)?;
            if before.is_empty() {
                return Ok((made, end));
            }
            before.push(made);
            let span = before[0].span;
            let body = Node::new(Kind::Block, "", before).at(span);
            return Ok((self.block_as_value(body), end));
        }
        // `{b} {a}` where both do something: they are worked out in the order they stand in.
        if let Some((at, text)) = &template {
            let acting = args.iter().chain(named.iter().map(|a| &a.value));
            let names: Vec<&str> = named.iter().map(|a| a.name.as_str()).collect();
            let count = args.len() - at - 1;
            let is_told = acting.filter(|v| template::acts(v)).count() > 1;
            let numbered = is_told.then(|| template::numbered(text, &names, count));
            if let Some(text) = numbered.flatten() {
                let span = args[*at].span;
                args[*at] = Node::new(Kind::Str, text, vec![]).at(span);
                args.extend(named.into_iter().map(|a| a.value));
                return Ok((called_macro(name, args, &elements), end));
            }
        }
        // Names that no program can have, so that no variable is taken for one of them.
        if let Some((at, text)) = template {
            let is_named = |n: &str| named.iter().any(|a| a.name == n);
            let span = args[at].span;
            args[at] =
                Node::new(Kind::Str, template::with_reserved(&text, is_named), vec![]).at(span);
        }
        let mut made = called_macro(name, args, &elements);
        let done = put_named(&mut made, &mut named);
        let unused = named.iter().find(|a| !a.is_used);
        let unused = unused.map(|a| format!("the text has no `{{{}}}`", a.name));
        match done.err().or(unused) {
            Some(why) => self.err("E0002", why),
            None => self.without_iterators(made).map(|n| (n, end)),
        }
    }

    /// `let mut r = 1..9; r.next(); println!("{:?}", r);` writes `2..9`, and an iterator over a
    /// list `Iter([..])`. What is still to come is a list here, which would be written as one.
    fn without_iterators(&self, made: Node) -> R<Node> {
        fn shown<'n>(n: &'n Node, is_it: &dyn Fn(&str) -> bool) -> Option<&'n str> {
            match n.kind {
                Kind::Var => Some(n.val.as_str()).filter(|name| is_it(name)),
                Kind::Ref => shown(&n.kids[0], is_it),
                Kind::Call if matches!(&*n.val, "format" | "dbg" | "clone" | ".clone" | "some") => {
                    n.kids.iter().find_map(|k| shown(k, is_it))
                }
                // The values of a tuple or a list.
                Kind::StructLit | Kind::FieldInit | Kind::ArrayLit => {
                    n.kids.iter().find_map(|k| shown(k, is_it))
                }
                _ => None,
            }
        }
        if self.handed_out.is_empty() {
            return Ok(made);
        }
        let is_it = |name: &str| {
            let mut known = self.handed_out.iter();
            known.any(|(n, until)| n == name && self.pos < *until)
        };
        match made.kids.iter().find_map(|k| shown(k, &is_it)) {
            Some(name) => self.err(
                "E0002",
                format!("`{name}` gives its values one by one; what is still to come is written as a list: `{name}.clone().collect::<Vec<_>>()`"),
            ),
            None => Ok(made),
        }
    }
}
