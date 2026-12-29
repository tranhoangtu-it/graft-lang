//! `as_str()` of a JSON value. A string of Rust has it too, and there it says nothing,
//! so it is left out when a file is read. It gives an `option` only for a JSON value,
//! and that shows in what is done with it, which in Rust a `str` does not allow. It is
//! read as `as_text` then.

use crate::ast::Node;
use crate::lexer::T;

use super::{habits, Parser};

/// What only an `Option` has.
const OF_OPTION: [&str; 11] = [
    "unwrap",
    "unwrap_or",
    "unwrap_or_default",
    "unwrap_or_else",
    "expect",
    "map",
    "map_or",
    "is_some",
    "is_none",
    "ok_or",
    "and_then",
];

impl Parser {
    /// Whether what comes next can only be done with an `option`.
    pub(super) fn gives_option(&self) -> bool {
        let token = |ahead: usize| self.toks.get(self.pos + ahead).map(|t| &t.t);
        let word = |ahead: usize| match token(ahead) {
            Some(T::Ident(w)) => Some(w.as_str()),
            _ => None,
        };
        let is_of_option = |w: &str| OF_OPTION.contains(&w.split('.').next().unwrap_or(w));
        match token(0) {
            Some(T::Dot) => word(1).is_some_and(is_of_option),
            Some(T::Question) => true,
            // `x.as_str() == Some(..)`
            Some(T::EqEq | T::NotEq) => matches!(word(1), Some("Some" | "None")),
            _ => word(0)
                .and_then(|w| w.strip_prefix('.'))
                .is_some_and(is_of_option),
        }
    }

    /// The value that stands before this point, which a pattern takes for an `option`:
    /// an `as_str()` that was just left out is put back.
    pub(super) fn as_option(&self, value: Node) -> Node {
        if self.said_str == Some(self.pos) {
            return habits::call(".as_text", vec![value]);
        }
        habits::as_option(value)
    }
}
