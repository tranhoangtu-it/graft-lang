//! `println!("{v:?} {:?}", v.pop())`: Rust works out what follows the text first, and looks at the
//! variables in its braces last. Here the values go from left to right, so one that follows the
//! text and changes such a variable is worked out before: `{ let value_1 = v.pop(); .. }`.

use super::Parser;
use crate::ast::{Kind, Node};
use crate::lexer::T;
use crate::template;

/// Functions of the library that change what they are called on. All others look at it, or can't
/// be called where the text needs it afterwards.
const CHANGES: [&str; 26] = [
    "pop",
    "pop_front",
    "pop_back",
    "pop_first",
    "pop_last",
    "push",
    "push_str",
    "push_back",
    "push_front",
    "insert",
    "remove",
    "swap_remove",
    "take",
    "replace",
    "next",
    "next_back",
    "nth",
    "by_ref",
    "drain",
    "split_off",
    "get_or_insert",
    "get_or_insert_with",
    "or_insert",
    "or_default",
    "entry",
    "read_line",
];

/// The variable that a place starts with, or the value a function is called on.
fn root(n: &Node) -> Option<&str> {
    match n.kind {
        Kind::Var => n.val.split('.').next(),
        Kind::Field | Kind::Index | Kind::Ref | Kind::Unary | Kind::Try => root(n.kids.first()?),
        Kind::Call if n.val.starts_with('.') => root(n.kids.first()?),
        _ => None,
    }
}

fn mentions(n: &Node, name: &str) -> bool {
    let is_it = matches!(n.kind, Kind::Var) && n.val.split('.').next() == Some(name);
    is_it || n.kids.iter().any(|k| mentions(k, name))
}

impl Parser {
    /// `{ let a = f(); a + 1 }`: the block gives its last value, as an arm does.
    pub(super) fn block_as_value(&mut self, body: Node) -> Node {
        let span = body.span;
        self.tails = true;
        let any = Node::new(Kind::Pattern, "_", vec![]).at(span);
        let arm = Node::new(Kind::Arm, "", vec![any, body]).at(span);
        let value = Node::new(Kind::Int, "0", vec![]).at(span);
        Node::new(Kind::Match, "", vec![value, arm]).at(span)
    }

    /// What is worked out before the macro `name` with these arguments, which get names for it.
    pub(super) fn worked_out_before(&self, name: &str, args: &mut [Node]) -> Vec<Node> {
        let at = match name {
            "write" | "writeln" | "assert" | "debug_assert" => 1,
            "assert_eq" | "assert_ne" | "debug_assert_eq" => 2,
            _ => 0,
        };
        let Some(text) = args.get(at).filter(|a| a.kind == Kind::Str) else {
            return Vec::new();
        };
        let values = &args[at + 1..];
        if values.is_empty() || !text.val.contains('{') {
            return Vec::new();
        }
        let shown = template::shown_names(&text.val);
        let changes = |v: &Node| self.changes_any(v, &shown);
        let Some(last) = values.iter().rposition(changes) else {
            return Vec::new();
        };
        let mut end = String::new();
        while (0..=last).any(|i| {
            let name = format!("value_{}{end}", i + 1);
            shown.contains(&name) || args.iter().any(|a| mentions(a, &name))
        }) {
            end.push('_');
        }
        let mut before = Vec::new();
        for (i, value) in args[at + 1..=at + 1 + last].iter_mut().enumerate() {
            // A place or a literal is the same before and after.
            let is_done = value.kids.is_empty() || matches!(value.kind, Kind::Field | Kind::Ref);
            if is_done {
                continue;
            }
            let (name, span) = (format!("value_{}{end}", i + 1), value.span);
            let named = Node::new(Kind::Var, &name, vec![]).at(span);
            let unknown = Node::new(Kind::Type, "_", vec![]).at(span);
            let value = std::mem::replace(value, named);
            before.push(Node::new(Kind::Let, name, vec![unknown, value]).at(span));
        }
        before
    }

    /// Whether working out `n` can change one of these variables.
    fn changes_any(&self, n: &Node, names: &[String]) -> bool {
        let is_one = |root: Option<&str>| root.is_some_and(|r| names.iter().any(|n| n == r));
        let of_first = || is_one(n.kids.first().and_then(root));
        let does = match n.kind {
            Kind::Ref if n.val == "&mut" => of_first(),
            Kind::Assign => is_one(n.val.split('.').next()),
            Kind::AssignIndex => of_first(),
            Kind::Call => match n.val.strip_prefix('.') {
                Some(f) => of_first() && (CHANGES.contains(&f) || self.takes_mut_self(f)),
                None => false,
            },
            _ => false,
        };
        does || n.kids.iter().any(|k| self.changes_any(k, names))
    }

    /// Whether the file has a function `name` that takes `&mut self`.
    fn takes_mut_self(&self, name: &str) -> bool {
        let is_it = |t: &T| matches!(t, T::Ident(n) if n == name);
        let mut heads = (self.toks.windows(2).enumerate())
            .filter(|(_, w)| w[0].t == T::Fn && is_it(&w[1].t))
            .map(|(i, _)| i + 2);
        // The tokens of what was read are gone.
        let was_read = self.changers.iter().any(|f| f == name);
        was_read
            || heads.any(|from| {
                let params = self.toks[from..].iter().skip_while(|t| t.t != T::LParen);
                let mut params = params.skip(1).take(4).map(|t| &t.t);
                params.next() == Some(&T::Amp) && params.any(|t| *t == T::Mut)
            })
    }
}
