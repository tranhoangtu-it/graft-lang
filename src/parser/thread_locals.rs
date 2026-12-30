//! `thread_local!`, whose values each thread has for itself. A program with one thread cannot
//! tell them from a `static`, which gets its value when it is first asked for as well.

use crate::lexer::{SyntaxError, Token, T};

const ONLY_ONE: &str = "each thread has a value of its own for what `thread_local!` declares, and here all threads would share one; keep it in a variable of the function that the thread runs, or share one with `static NAME: Mutex<T> = Mutex::new(..);`";

fn is_word(t: &Token, word: &str) -> bool {
    matches!(&t.t, T::Ident(w) if w == word)
}

/// Where such a declaration begins in the tokens from `from` on.
fn next_one(toks: &[Token], from: usize) -> Option<usize> {
    let is_one = |w: &[Token]| {
        (is_word(&w[0], "thread_local") || is_word(&w[0], "std::thread_local"))
            && w[1].t == T::Bang
            && matches!(w[2].t, T::LBrace | T::LParen)
    };
    let at = toks[from..].windows(3).position(is_one)?;
    Some(from + at)
}

/// Where the bracket at `open` closes.
fn closing(toks: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, t) in toks.iter().enumerate().skip(open) {
        match t.t {
            T::LBrace | T::LParen | T::LBracket => depth += 1,
            T::RBrace | T::RParen | T::RBracket => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(i);
        }
    }
    None
}

/// Reads every `thread_local!` of a file as the declarations in it, and `NAME.with(f)` as a call
/// of a function that is lent the value.
pub(super) fn as_statics(toks: &mut Vec<Token>) -> Vec<SyntaxError> {
    let Some(first) = next_one(toks, 0) else {
        return Vec::new();
    };
    let starts_threads = |t: &Token| match &t.t {
        T::Ident(w) => matches!(w.rsplit([':', '.']).next(), Some("spawn" | "scope")),
        _ => false,
    };
    if toks.iter().any(starts_threads) {
        return vec![SyntaxError {
            code: "E0408",
            msg: ONLY_ONE.to_string(),
            start: toks[first].start,
            end: toks[first + 1].end,
        }];
    }
    let mut names = Vec::new();
    let mut next = Some(first);
    while let Some(at) = next {
        let Some(end) = closing(toks, at + 2) else {
            break;
        };
        let after = usize::from(toks.get(end + 1).is_some_and(|t| t.t == T::Semi));
        let inside: Vec<Token> = toks.splice(at..=end + after, []).collect();
        let last = inside.len() - 1 - after;
        let mut kept = inside[3..last].to_vec();
        let above = inside[0].comments.iter().chain(&inside[last].comments);
        if let Some(first) = kept.first_mut() {
            first.comments.splice(0..0, above.cloned());
        }
        for w in kept.windows(2) {
            if let (T::Ident(word), T::Ident(name)) = (&w[0].t, &w[1].t) {
                if word == "static" {
                    names.push(name.clone());
                }
            }
        }
        // The last one need not end with a `;`.
        if let Some(end) = kept.last().filter(|t| t.t != T::Semi).cloned() {
            kept.push(Token {
                t: T::Semi,
                comments: Vec::new(),
                ..end
            });
        }
        let count = kept.len();
        toks.splice(at..at, kept);
        next = next_one(toks, at + count);
    }
    for i in (0..toks.len().saturating_sub(1)).rev() {
        let T::Ident(word) = &toks[i].t else {
            continue;
        };
        let Some((name, function)) = word.rsplit_once('.') else {
            continue;
        };
        let known = match function {
            "with" => "with_local",
            "with_borrow" => "with_borrow",
            "with_borrow_mut" => "with_borrow_mut",
            _ => continue,
        };
        if toks[i + 1].t != T::LParen || !names.iter().any(|n| n == name) {
            continue;
        }
        let made = |t: T| Token {
            t,
            comments: Vec::new(),
            ..toks[i].clone()
        };
        let lent = [T::Amp, T::Ident(name.to_string()), T::Comma].map(made);
        toks[i].t = T::Ident(known.to_string());
        toks.splice(i + 2..i + 2, lent);
    }
    Vec::new()
}
