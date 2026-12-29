//! `mod name;` and `#[cfg(test)] mod tests { .. }` of Rust. Which modules there are follows
//! from the files, and a test is a function called `test_..`, so the first is left out, and of
//! the second what stands inside.

use crate::lexer::{Token, T};

fn is_word(t: Option<&Token>, word: &str) -> bool {
    matches!(t.map(|t| &t.t), Some(T::Ident(w)) if w == word)
}

/// The number of tokens that `#[word]` or, with `inside`, `#[word(inside)]` takes at `at`.
fn attribute(toks: &[Token], at: usize, word: &str, inside: Option<&str>) -> Option<usize> {
    let is = |i: usize, t: &T| toks.get(at + i).is_some_and(|x| x.t == *t);
    if !is(0, &T::Hash) || !is(1, &T::LBracket) || !is_word(toks.get(at + 2), word) {
        return None;
    }
    match inside {
        None => is(3, &T::RBracket).then_some(4),
        Some(inside) => (is(3, &T::LParen)
            && is_word(toks.get(at + 4), inside)
            && is(5, &T::RParen)
            && is(6, &T::RBracket))
        .then_some(7),
    }
}

/// Attributes that talk to the compiler of Rust, to its tools or to readers, and change nothing
/// about what a program does.
const SAYS_NOTHING: [&str; 14] = [
    "allow",
    "warn",
    "deny",
    "forbid",
    "expect",
    "doc",
    "inline",
    "must_use",
    "cold",
    "non_exhaustive",
    "deprecated",
    "repr",
    "track_caller",
    "rustfmt::skip",
];

/// The number of tokens that such an attribute takes at `at`: `#[allow(..)]` or `#![allow(..)]`.
fn says_nothing(toks: &[Token], at: usize) -> Option<usize> {
    let is = |i: usize, t: &T| toks.get(i).is_some_and(|x| x.t == *t);
    if !is(at, &T::Hash) {
        return None;
    }
    let from = at + 1 + usize::from(is(at + 1, &T::Bang));
    let is_one = SAYS_NOTHING
        .iter()
        .any(|word| is_word(toks.get(from + 1), word));
    if !is(from, &T::LBracket) || !is_one {
        return None;
    }
    let mut open = 0;
    let end = toks[from..].iter().position(|t| {
        match t.t {
            T::LBracket => open += 1,
            T::RBracket => open -= 1,
            _ => {}
        }
        open == 0
    });
    end.map(|end| from + end + 1 - at)
}

/// Where the brace closes that opens at `from`.
fn closing(toks: &[Token], from: usize) -> Option<usize> {
    let mut open = 0;
    (from..toks.len()).find(|i| {
        match toks[*i].t {
            T::LBrace => open += 1,
            T::RBrace => open -= 1,
            _ => {}
        }
        open == 0
    })
}

/// Whether an item can start at `at`.
fn begins_item(toks: &[Token], at: usize) -> bool {
    at.checked_sub(1).is_none_or(|before| {
        matches!(
            toks[before].t,
            T::Semi | T::RBrace | T::RBracket | T::RParen | T::LBrace
        ) || is_word(toks.get(before), "pub")
    })
}

/// The tokens without the ways of Rust to declare modules and tests.
pub(super) fn unwrap(toks: &mut Vec<Token>) {
    let is_one = |t: &Token| match &t.t {
        T::Hash => true,
        T::Ident(w) => w == "mod",
        _ => false,
    };
    if !toks.iter().any(is_one) {
        return;
    }
    let mut left_out = vec![false; toks.len()];
    let mut is_test = false;
    let mut is_for_tests = false;
    let mut at = 0;
    while at < toks.len() {
        if let Some(count) = says_nothing(toks, at) {
            left_out[at..at + count].fill(true);
            at += count;
            continue;
        }
        if let Some(count) = attribute(toks, at, "cfg", Some("test")) {
            left_out[at..at + count].fill(true);
            is_for_tests = true;
            at += count;
            continue;
        }
        if let Some(count) = attribute(toks, at, "test", None) {
            left_out[at..at + count].fill(true);
            is_test = true;
            at += count;
            continue;
        }
        if toks[at].t == T::Fn && std::mem::take(&mut is_test) {
            if let Some(T::Ident(name)) = toks.get_mut(at + 1).map(|t| &mut t.t) {
                if !name.starts_with("test_") {
                    name.insert_str(0, "test_");
                }
            }
        }
        let is_module = is_word(toks.get(at), "mod")
            && begins_item(toks, at)
            && matches!(toks.get(at + 1).map(|t| &t.t), Some(T::Ident(_)));
        if is_module {
            let is_tests = is_for_tests || is_word(toks.get(at + 1), "tests");
            let mut from = at;
            if at > 0 && is_word(toks.get(at - 1), "pub") {
                from -= 1;
            } else if at > 3 && is_word(toks.get(at - 4), "pub") && toks[at - 1].t == T::RParen {
                from -= 4;
            }
            match toks.get(at + 2).map(|t| &t.t) {
                Some(T::Semi) => left_out[from..at + 3].fill(true),
                Some(T::LBrace) if is_tests => {
                    left_out[from..at + 3].fill(true);
                    if let Some(end) = closing(toks, at + 2) {
                        left_out[end] = true;
                    }
                }
                _ => {}
            }
        }
        if !is_word(toks.get(at), "pub") {
            is_for_tests = false;
        }
        at += 1;
    }
    // What was said about something that is left out goes to what comes next.
    let mut comments = Vec::new();
    let mut kept = Vec::with_capacity(toks.len());
    for (mut t, is_out) in std::mem::take(toks).into_iter().zip(left_out) {
        if is_out {
            comments.append(&mut t.comments);
            continue;
        }
        if !comments.is_empty() {
            comments.append(&mut t.comments);
            t.comments = std::mem::take(&mut comments);
        }
        kept.push(t);
    }
    *toks = kept;
}
