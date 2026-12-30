//! What can be read of a text that does not parse, so that the names in it are not lost
//! while one is typing. The item around each error is emptied, or blanked if that does not
//! do, and the file is parsed again. Every byte keeps its place.

use crate::ast::Node;
use crate::lexer::SyntaxError;
use crate::parser::{parse_one_of, Beside};

/// How often a file is parsed again before what is left of it is given up.
const MAX_ROUNDS: usize = 24;

/// Where the items start: the lines that begin with the word of a declaration. In a module
/// inside of the file they are indented, and the lines that open and close it are parts as well.
fn starts(text: &str) -> Vec<usize> {
    const WORDS: [&str; 7] = ["fn ", "struct ", "enum ", "const ", "pub ", "impl", "#"];
    let mut at = 0;
    let mut found = vec![0];
    // How far the lines are indented that open the modules around this one.
    let mut modules: Vec<usize> = Vec::new();
    for line in text.split_inclusive('\n') {
        let inner = line.trim_start_matches([' ', '\t']);
        let indent = line.len() - inner.len();
        let is_module = opens_module(inner);
        if modules.last() == Some(&indent) && inner.starts_with('}') {
            modules.pop();
            found.push(at + indent);
        } else if modules.last().is_none_or(|m| indent > *m) && (indent == 0 || !modules.is_empty())
        {
            // What is inside of a function is indented further than what its module has.
            let is_deeper = modules.last().is_some_and(|m| indent > m + 4);
            let is_start = is_module || WORDS.iter().any(|w| inner.starts_with(w));
            if at > 0 && is_start && !is_deeper {
                found.push(at + indent);
            }
            if is_module && !is_deeper {
                modules.push(indent);
                found.push(at + line.len());
            }
        }
        at += line.len();
    }
    found.dedup();
    found
}

/// Whether a line is `mod name {`, with or without a `pub`.
fn opens_module(line: &str) -> bool {
    let line = line.trim_end();
    let rest = match line.strip_prefix("pub") {
        Some(rest) if rest.starts_with('(') => rest.split_once(')').map_or("", |(_, r)| r),
        Some(rest) => rest,
        None => line,
    };
    rest.trim_start().starts_with("mod ") && line.ends_with('{')
}

/// The part of a text with the item around `offset`.
pub fn item_around(text: &str, offset: usize) -> (usize, usize) {
    let starts = starts(text);
    let part = starts.partition_point(|&s| s <= offset).saturating_sub(1);
    let from = starts.get(part).copied().unwrap_or(0);
    let to = starts.get(part + 1).copied().unwrap_or(text.len());
    (from, to.max(offset))
}

/// The text with everything before `from` as spaces, so that what follows keeps its place.
pub fn blank_before(text: &str, from: usize) -> String {
    let mut bytes = text.as_bytes().to_vec();
    blank(&mut bytes, 0, from);
    // Only whole characters were blanked, a byte at a time.
    String::from_utf8(bytes).unwrap_or_else(|_| text.to_string())
}

/// Turns everything from `from` to `to` into spaces, lines staying lines.
fn blank(bytes: &mut [u8], from: usize, to: usize) {
    if let Some(part) = bytes.get_mut(from..to) {
        for b in part {
            if !matches!(*b, b'\n' | b'\r') {
                *b = b' ';
            }
        }
    }
}

/// Keeps the head of a function and empties its body, so that its name and signature stay.
/// False when there is no body to empty.
fn empty_body(bytes: &mut [u8], from: usize, to: usize) -> bool {
    let Some(item) = bytes.get(from..to) else {
        return false;
    };
    let Some(open) = item.iter().position(|b| *b == b'{') else {
        return false;
    };
    let is_function = item.starts_with(b"fn ") || item.starts_with(b"pub fn ");
    let used = item.iter().rposition(|b| !b.is_ascii_whitespace());
    let Some(last) = used.filter(|last| *last > open) else {
        return false;
    };
    if !is_function {
        return false;
    }
    blank(bytes, from + open + 1, to);
    // The `}` goes where the last character was, or right behind the `{`.
    if let Some(b) = bytes.get_mut(from + last) {
        if matches!(*b, b' ') {
            *b = b'}';
        }
    }
    true
}

pub fn parse_around_errors(
    text: &str,
    file: u32,
    module: &str,
    beside: &Beside,
    errors: &[SyntaxError],
) -> Vec<Node> {
    let starts = starts(text);
    // How far each part was taken apart already: not, its body, all of it.
    let mut done = vec![0u8; starts.len()];
    let mut bytes = text.as_bytes().to_vec();
    let mut errors = errors.to_vec();
    for _ in 0..MAX_ROUNDS {
        for error in &errors {
            let at = error.start as usize;
            let mut part = starts.partition_point(|&s| s <= at).saturating_sub(1);
            // The error of one that is blank already comes from one before it.
            while part > 0 && done.get(part) == Some(&2) {
                part -= 1;
            }
            let from = starts.get(part).copied().unwrap_or(0);
            let to = starts.get(part + 1).copied().unwrap_or(text.len());
            let Some(state) = done.get_mut(part) else {
                continue;
            };
            if *state == 0 && empty_body(&mut bytes, from, to) {
                *state = 1;
            } else {
                blank(&mut bytes, from, to);
                *state = 2;
            }
        }
        // Only whole characters were blanked, a byte at a time.
        let Ok(rest) = std::str::from_utf8(&bytes) else {
            break;
        };
        match parse_one_of(rest, file, module, beside) {
            Ok(parsed) => return parsed.items,
            Err(left) => errors = left,
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        let beside = Beside::default();
        let errors = parse_one_of(text, 0, "", &beside).expect_err("it is broken");
        let items = parse_around_errors(text, 0, "", &beside, &errors);
        items.into_iter().map(|i| i.val).collect()
    }

    #[test]
    fn what_parses_is_kept() {
        let text = "fn a() {\n    let x = ;\n}\n\nfn b() {}\n";
        assert_eq!(names(text), ["a", "b"]);
        let text = "fn a() {\n    if {\n\nfn b() {}\n\nstruct C { x: i64 }\n";
        assert!(names(text).contains(&"b".to_string()), "{:?}", names(text));
        assert_eq!(names("fn a() {}\nfn ( {\nfn c() { \"ế\n}\n")[0], "a");
        // One in a module leaves the others there.
        let text = "fn a() {}\n\npub mod m {\n    pub fn b() {}\n\n    fn c() {\n        let x = ;\n    }\n\n    mod n {\n        fn d() {}\n    }\n}\n\nfn e() {}\n";
        assert_eq!(names(text), ["a", "m::b", "m::c", "m::n::d", "e"]);
    }
}
