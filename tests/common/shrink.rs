//! Cuts a program that shows a fault down to the few lines that show it.
#![allow(dead_code)]

use std::time::{Duration, Instant};

/// How long one program is worked on at most.
const PATIENCE: Duration = Duration::from_secs(40);

/// A part of the text and what stands there instead.
type Cut = (usize, usize, String);

/// What says how values are lent or collected. Graft reads a program without it as well, and
/// Rust does not.
const NEEDED: [&str; 13] = [
    ".iter()",
    ".into_iter()",
    ".copied()",
    ".clone()",
    ".collect",
    ".to_string()",
    ".by_ref()",
    ".peekable()",
    ".len()",
    ".get()",
    ".borrow()",
    ".borrow_mut()",
    ".unwrap()",
];

/// Leaves out lines, steps of chains, statements of closures and elements of lists as long as
/// the program that is left still `fails`. It is Rust as far as this can tell.
pub fn shrink(src: &str, fails: impl Fn(&str) -> bool) -> String {
    let until = Instant::now() + PATIENCE;
    let mut best = src.to_string();
    loop {
        let before = best.len();
        for cuts in [lines, calls, bodies, elements] {
            let mut at = 0;
            while let Some((from, to, instead)) = cuts(&best).into_iter().nth(at) {
                if Instant::now() > until {
                    break;
                }
                let less = format!("{}{instead}{}", &best[..from], &best[to..]);
                match fails(&less) {
                    true => best = less,
                    false => at += 1,
                }
            }
            // What nobody uses any more goes at once: trying a program takes the time.
            let used = without_unused(&best);
            if used != best && fails(&used) {
                best = used;
            }
        }
        if best.len() == before || Instant::now() > until {
            return best;
        }
    }
}
/// The text without the variables and functions that are named only where they are made.
fn without_unused(text: &str) -> String {
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut text = text.to_string();
    loop {
        let is_unused = |cut: &Cut| {
            let line = text[cut.0..cut.1].trim_start();
            let starts = ["let mut ", "let ", "fn "];
            let rest = starts.iter().find_map(|start| line.strip_prefix(start));
            let name = rest.and_then(|rest| rest.split(|c| !is_name(c)).next());
            name.is_some_and(|name| {
                let count = text.split(|c| !is_name(c)).filter(|w| *w == name).count();
                !name.is_empty() && count == 1
            })
        };
        match lines(&text).into_iter().find(is_unused) {
            Some((from, to, _)) => text.replace_range(from..to, ""),
            None => return text,
        }
    }
}

/// Where what is opened at `from` is closed again, just behind that.
fn end_of(text: &str, from: usize) -> Option<usize> {
    let mut open = 0;
    let mut is_text = false;
    for (i, c) in text[from..].char_indices() {
        match c {
            '"' => is_text = !is_text,
            _ if is_text => {}
            '(' | '[' | '{' => open += 1,
            ')' | ']' | '}' => {
                open -= 1;
                if open == 0 {
                    return Some(from + i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Lines, each with those that belong to it: a whole function, a loop, a statement.
fn lines(text: &str) -> Vec<Cut> {
    let mut starts = vec![0];
    starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    let whole = |from: &usize| {
        let line_end = |at: usize| text[at..].find('\n').map_or(text.len(), |i| at + i + 1);
        let end = line_end(*from);
        let opens = text[*from..end].trim_end().ends_with(['{', '(']);
        let end = match opens {
            true => line_end(end_of(text, text[..end].trim_end().len() - 1)?),
            false => end,
        };
        (*from < end).then(|| (*from, end, String::new()))
    };
    let is_needed = |cut: &Cut| {
        let line = &text[cut.0..cut.1];
        line.starts_with("use ") || line.starts_with("fn main") || line.starts_with('}')
    };
    let mut all: Vec<Cut> = starts.iter().filter_map(whole).collect();
    all.retain(|cut| !is_needed(cut));
    all
}

/// `.name(..)`, a step of a chain.
fn calls(text: &str) -> Vec<Cut> {
    let whole = |(from, _): (usize, &str)| {
        let after = &text[from + 1..];
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let name = after.find(|c: char| !is_name(c)).filter(|n| *n > 0)?;
        let open = match after[name..].strip_prefix("::<") {
            Some(types) => name + 3 + types.find(">(")? + 1,
            None => name,
        };
        let is_call = after[open..].starts_with('(');
        let end = is_call.then(|| end_of(text, from + 1 + open)).flatten()?;
        Some((from, end, String::new()))
    };
    let is_needed = |cut: &Cut| NEEDED.iter().any(|n| text[cut.0..].starts_with(n));
    let mut all: Vec<Cut> = text.match_indices('.').filter_map(whole).collect();
    all.retain(|cut| !is_needed(cut));
    all
}

/// `{ statement; value }`, of which the value stays.
fn bodies(text: &str) -> Vec<Cut> {
    let whole = |(from, _): (usize, &str)| {
        let end = end_of(text, from)?;
        let inside = &text[from + 1..end - 1];
        let (_, value) = inside.rsplit_once("; ")?;
        (!inside.contains('\n')).then(|| (from, end, value.trim().to_string()))
    };
    text.match_indices("{ ").filter_map(whole).collect()
}

/// The elements of `vec![..]`.
fn elements(text: &str) -> Vec<Cut> {
    let mut all = Vec::new();
    for (from, open) in text.match_indices("vec![") {
        let Some(end) = end_of(text, from + open.len() - 1) else {
            continue;
        };
        let mut at = from + open.len();
        for part in text[at..end - 1].split(", ") {
            let behind = (at + part.len() + 2).min(end - 1);
            all.push((at, behind, String::new()));
            at = behind;
        }
    }
    all
}
