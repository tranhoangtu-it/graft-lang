//! Ranges with more numbers than anybody wants a list of, as `(1..u64::MAX).filter(f).take(5)`
//! and `let mut ids = 0..u32::MAX;`. They give their numbers one by one, as one without an end
//! does: `(1..u64::MAX).by_ref()`.

use crate::ast::{Kind, Node};

use super::habits::call;
use super::Parser;

/// From how many numbers on nobody means a list of all of them.
const MANY: i128 = 100_000_000;

/// Functions that would make a list of the numbers of a range, or of what they give for them.
const LISTS: [&str; 20] = [
    "map",
    "filter",
    "filter_map",
    "flat_map",
    "take",
    "skip",
    "take_while",
    "skip_while",
    "map_while",
    "enumerate",
    "zip",
    "chain",
    "scan",
    "inspect",
    "peekable",
    "nth",
    "next",
    "position",
    "find_map",
    "for_each",
];

impl Parser {
    /// The number that an expression stands for, as far as the text says it.
    pub(super) fn number(&self, n: &Node) -> Option<i128> {
        let kid = |at: usize| n.kids.get(at).and_then(|k| self.number(k));
        match (n.kind, n.val.as_str()) {
            (Kind::Int, digits) => crate::ast::wide_value(digits)?.try_into().ok(),
            (Kind::Var, name) => match name.strip_prefix("std::").unwrap_or(name) {
                "u32::MAX" => Some(u32::MAX.into()),
                "i32::MAX" => Some(i32::MAX.into()),
                "u64::MAX" | "usize::MAX" => Some(u64::MAX.into()),
                "i64::MAX" | "isize::MAX" => Some(i64::MAX.into()),
                name => {
                    let mut known = self.large.iter();
                    known.find(|(of, _)| of == name).map(|(_, value)| *value)
                }
            },
            (Kind::Unary, "-") => Some(-kid(0)?),
            (Kind::Binary, op) => {
                let (a, b) = (kid(0)?, kid(1)?);
                match op {
                    "+" => a.checked_add(b),
                    "-" => a.checked_sub(b),
                    "*" => a.checked_mul(b),
                    "<<" => a.checked_mul(1_i128.checked_shl(u32::try_from(b).ok()?)?),
                    _ => None,
                }
            }
            (Kind::Call, ".pow") => kid(0)?.checked_pow(u32::try_from(kid(1)?).ok()?),
            // `1_000_000_000u64` and `x as u64`
            (Kind::Call, function) if function.starts_with("to_") && n.kids.len() == 1 => kid(0),
            _ => None,
        }
    }

    /// Notes a constant that a range can end at.
    pub(super) fn note_large(&mut self, name: &str, value: &Node) {
        if let Some(value) = self.number(value).filter(|value| *value > MANY) {
            self.large.push((name.to_string(), value));
        }
    }

    /// How many numbers there are in a range, as far as the text says it.
    fn count(&self, n: &Node) -> Option<i128> {
        match (n.kind, n.val.as_str()) {
            (Kind::Range, "a..b" | "a..=b") => {
                let to = self.number(&n.kids[1])?;
                Some(to - self.number(&n.kids[0]).unwrap_or(0))
            }
            (Kind::Var, name) => {
                let mut known = self.far.iter().rev();
                let (_, until, count) = known.find(|(of, ..)| of == name)?;
                (self.pos < *until).then_some(*count)
            }
            (Kind::Call, ".rev" | "clone" | ".clone") => self.count(n.kids.first()?),
            (Kind::Call, ".step_by") => {
                let step = self.number(&n.kids[1]).unwrap_or(1).max(1);
                Some(self.count(&n.kids[0])? / step)
            }
            _ => None,
        }
    }

    /// Notes the variable that a value goes to, up to the end of the function.
    pub(super) fn note_far(&mut self, name: &str, value: &Node) {
        let count = self.count(value);
        if let Some(count) = count.filter(|_| value.kind == Kind::Range) {
            self.far
                .push((name.to_string(), self.end_of_function(), count));
        } else if self.far.iter().any(|(of, ..)| of == name) {
            self.far.retain(|(of, ..)| of != name);
        }
    }

    /// Notes a variable that gives its values one by one, up to the end of the function.
    pub(super) fn note_lazy(&mut self, name: &str, is_lazy: bool) {
        self.lazy.retain(|(of, _)| of != name);
        if is_lazy {
            self.lazy.push((name.to_string(), self.end_of_function()));
        }
    }

    /// Whether a chain of calls starts at such a variable.
    pub(super) fn is_of_lazy(&self, n: &Node) -> bool {
        match n.kind {
            Kind::Var => {
                let mut known = self.lazy.iter();
                known.any(|(of, until)| *of == n.val && self.pos < *until)
            }
            Kind::Call if n.val.starts_with('.') => {
                n.kids.first().is_some_and(|k| self.is_of_lazy(k))
            }
            _ => false,
        }
    }

    fn end_of_function(&self) -> usize {
        let mut rest = self.toks[self.pos..].iter();
        let end = rest.position(|t| t.t == crate::lexer::T::Fn);
        end.map_or(self.toks.len(), |end| self.pos + end)
    }

    pub(super) fn is_far(&self, n: &Node) -> bool {
        self.count(n).is_some_and(|count| count > MANY)
    }

    /// The arguments of the function `name`, the first of which is what it is called on, with
    /// such ranges giving their numbers one by one.
    pub(super) fn one_after_the_other(&self, name: &str, args: &mut [Node]) {
        if !LISTS.contains(&name) {
            return;
        }
        let count = if matches!(name, "zip" | "chain") {
            2
        } else {
            1
        };
        for arg in args.iter_mut().take(count) {
            if self.is_far(arg) {
                *arg = asked(std::mem::replace(arg, call("empty", vec![])));
            }
        }
    }
}

/// `range.by_ref()`, of a copy where it has a name.
pub(super) fn asked(range: Node) -> Node {
    let span = range.span;
    let own = match range.kind {
        Kind::Var => call("clone", vec![range]).at(span),
        _ => range,
    };
    call(".by_ref", vec![own]).at(span)
}
