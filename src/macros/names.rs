//! The variables a macro makes are its own: a `let x` in its text is not the `x` of the
//! arguments, nor one of the function that calls it. Where the two would meet, the macro's gets
//! another name.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use super::tokens::{close_of, is_reserved, open_of, Tok, K};

/// Whether a word can be the name of a variable. Those of types and constants start with a
/// great letter.
fn may_be_variable(t: &Tok) -> bool {
    t.is_word()
        && t.s != "_"
        && !is_reserved(&t.s)
        && t.s.starts_with(|c: char| c.is_lowercase() || c == '_')
}

/// The next one, or the one before, that is seen.
fn next<'t, 's>(t: &'t [Tok<'s>], i: usize) -> Option<&'t Tok<'s>> {
    t.get(i + 1..)?.iter().find(|t| !t.is_hidden())
}

fn before<'t, 's>(t: &'t [Tok<'s>], i: usize) -> Option<&'t Tok<'s>> {
    t.get(..i)?.iter().rev().find(|t| !t.is_hidden())
}

fn seen(t: Option<&Tok>, any_of: &[&str]) -> bool {
    t.is_some_and(|t| any_of.iter().any(|s| t.is(s)))
}

/// Whether the `{` at `at` starts the fields of a value or a pattern.
fn holds_fields(t: &[Tok], at: usize) -> bool {
    let is_type = |t: &Tok| {
        t.is_word() && (t.s == "Self" || t.s.starts_with(char::is_uppercase)) || t.is(">")
    };
    t[at].is("{") && before(t, at).is_some_and(is_type)
}

/// For every token the bracket it stands in.
fn brackets(t: &[Tok]) -> Vec<Option<usize>> {
    let mut open = Vec::new();
    let mut out = Vec::with_capacity(t.len());
    for (i, tok) in t.iter().enumerate() {
        if tok.k == K::Close {
            open.pop();
        }
        out.push(open.last().copied());
        if tok.k == K::Open {
            open.push(i);
        }
    }
    out
}

/// The end of what starts at `from`: the first of `ends` that is in no bracket.
fn until(t: &[Tok], from: usize, ends: &[&str]) -> usize {
    let mut i = from;
    while i < t.len() {
        if ends.iter().any(|e| t[i].is(e)) || t[i].k == K::Close {
            return i;
        }
        i = match t[i].k {
            K::Open => close_of(t, i).map_or(t.len(), |end| end + 1),
            _ => i + 1,
        };
    }
    t.len()
}

/// The start of the pattern that ends before the `=>` at `at`.
fn arm_start(t: &[Tok], at: usize) -> usize {
    let mut i = at;
    while i > 0 {
        let last = i - 1;
        if t[last].is(",") || t[last].k == K::Open {
            return i;
        }
        i = match t[last].k {
            K::Close => match open_of(t, last) {
                // The block of the arm before it.
                Some(open) if t[last].is("}") && !holds_fields(t, open) => return i,
                Some(open) => open,
                None => return i,
            },
            _ => last,
        };
    }
    0
}

/// The places where a variable gets its name, each with whether a `let` does it.
pub(super) fn made(t: &[Tok]) -> Vec<(usize, bool)> {
    let inside = brackets(t);
    let mut out = Vec::new();
    let mut pattern = |from: usize, to: usize, by_let: bool| {
        for i in from..to.min(t.len()) {
            let is_label = seen(next(t, i), &[":"])
                && inside[i].is_some_and(|open| open >= from && t[open].is("{"));
            let is_name = may_be_variable(&t[i])
                && !is_label
                && !seen(next(t, i), &["(", "{", "::", "!"])
                && !seen(before(t, i), &[".", "::"]);
            if is_name {
                out.push((i, by_let));
            }
        }
    };
    for (i, tok) in t.iter().enumerate() {
        match (tok.k, &*tok.s) {
            (K::Word, "let") => pattern(i + 1, until(t, i + 1, &["=", ":", ";", "else"]), true),
            (K::Word, "for") => {
                let end = until(t, i + 1, &["in", "{", ";", ","]);
                if t.get(end).is_some_and(|t| t.is("in")) {
                    pattern(i + 1, end, false);
                }
            }
            (K::Punct, "=>") => {
                let from = arm_start(t, i);
                pattern(from, until(t, from, &["if", "=>"]), false);
            }
            (K::Punct, "|") if starts_closure(t, i) => {
                let end = until(t, i + 1, &["|"]);
                parameters(t, i + 1, end, &mut pattern);
            }
            (K::Word, "fn") => {
                // Past the name and its types.
                let open = until(t, i + 1, &["(", "{", ";"]);
                if t.get(open).is_some_and(|t| t.is("(")) {
                    let end = close_of(t, open).unwrap_or(open);
                    parameters(t, open + 1, end, &mut pattern);
                }
            }
            _ => {}
        }
    }
    out
}

fn parameters(t: &[Tok], from: usize, to: usize, pattern: &mut impl FnMut(usize, usize, bool)) {
    let mut i = from;
    while i < to {
        let end = until(&t[..to], i, &[","]);
        pattern(i, until(&t[..end], i, &[":"]), false);
        i = end + 1;
    }
}

fn starts_closure(t: &[Tok], i: usize) -> bool {
    match before(t, i) {
        None => true,
        Some(last) if last.k == K::Open => true,
        Some(last) => seen(
            Some(last),
            &[
                ",", "=", "=>", ";", "}", "move", "return", ":", "&&", "||", "else",
            ],
        ),
    }
}

/// The names that a text has between `{` and `}`, as in `"{x:?}"`.
fn names_in_text(text: &str) -> impl Iterator<Item = &str> {
    text.split('{').skip(1).filter_map(|part| {
        let len = part
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(part.len());
        let name = &part[..len];
        let is_name = name.starts_with(|c: char| c.is_alphabetic() || c == '_');
        (is_name && part[len..].starts_with([':', '}'])).then_some(name)
    })
}

/// Whether the text at `i` is one that `format!` or the like reads.
fn is_template(t: &[Tok], inside: &[Option<usize>], i: usize) -> bool {
    const READS: [&str; 16] = [
        "println",
        "print",
        "eprintln",
        "eprint",
        "format",
        "format_args",
        "write",
        "writeln",
        "panic",
        "assert",
        "assert_eq",
        "assert_ne",
        "debug_assert",
        "debug_assert_eq",
        "unreachable",
        "todo",
    ];
    t[i].is_text()
        && inside[i].is_some_and(|open| {
            open >= 2 && t[open - 1].is("!") && READS.iter().any(|name| t[open - 2].is(name))
        })
}

/// The text of a template with the variable `old` under its new name.
fn renamed_in_text(text: &str, old: &str, new: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut parts = text.split('{');
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        out.push('{');
        let rest = part
            .strip_prefix(old)
            .filter(|r| r.starts_with([':', '}']));
        match rest {
            Some(rest) => {
                out.push_str(new);
                out.push_str(rest);
            }
            None => out.push_str(part),
        }
    }
    // `{:>width$}`
    let (marked, fresh) = (format!("{old}$"), format!("{new}$"));
    for before in [">", "<", "^", ":", "."] {
        out = out.replace(&format!("{before}{marked}"), &format!("{before}{fresh}"));
    }
    out
}

/// What there is around a call that matters for names.
pub(super) struct Around<'a> {
    /// The variables that got their names between the macro and its call, or in the function
    /// that calls it, and that can be seen there.
    pub(super) visible: &'a HashSet<String>,
    /// How often each word stands in the file.
    pub(super) words: &'a mut HashMap<String, usize>,
    /// The words of the macro itself.
    pub(super) own: &'a [String],
    /// What it stands for are statements among those of the caller.
    pub(super) is_open: bool,
}

impl Around<'_> {
    fn is_elsewhere(&self, name: &str) -> bool {
        let all = self.words.get(name).copied().unwrap_or(0);
        all > self.own.iter().filter(|w| *w == name).count()
    }

    fn fresh(&mut self, name: &str) -> String {
        let mut number = 2;
        loop {
            let new = format!("{name}_{number}");
            if !self.words.contains_key(&new) {
                self.words.insert(new.clone(), 1);
                return new;
            }
            number += 1;
        }
    }
}

/// Gives the variables of the macro names of their own where they need them. An error is about
/// a variable that the macro finds where it is written, and another one hides where it is
/// called.
pub(super) fn keep_apart(t: &mut Vec<Tok>, around: &mut Around) -> Result<(), String> {
    let all = made(t);
    let inside = brackets(t);
    // Everything of the arguments that can be the name of a variable.
    let mut foreign: HashSet<String> = HashSet::new();
    for (i, tok) in t.iter().enumerate().filter(|(_, t)| !t.own) {
        match tok.k {
            K::Life => _ = foreign.insert(tok.s.to_string()),
            K::Word if !seen(before(t, i), &[".", "::"]) => _ = foreign.insert(tok.s.to_string()),
            K::Lit if tok.is_text() => {
                foreign.extend(names_in_text(&tok.s).map(str::to_string));
            }
            _ => {}
        }
    }
    let mut own: Vec<(String, bool)> = Vec::new();
    for &(i, by_let) in all.iter().filter(|(i, _)| t[*i].own) {
        let leaks = around.is_open && by_let && inside[i].is_none();
        let name = t[i].s.to_string();
        match own.iter_mut().find(|(n, _)| *n == name) {
            Some((_, l)) => *l |= leaks,
            None => own.push((name, leaks)),
        }
    }
    let labels: Vec<String> = (0..t.len())
        .filter(|&i| t[i].own && t[i].k == K::Life && seen(next(t, i), &[":"]))
        .map(|i| t[i].s.to_string())
        .filter(|label| foreign.contains(label))
        .collect();
    check_free(t, &all, &own, around.visible)?;
    let mut renames: Vec<(String, String)> = Vec::new();
    for (name, leaks) in own {
        if foreign.contains(&name) || leaks && around.is_elsewhere(&name) {
            let new = around.fresh(&name);
            renames.push((name, new));
        }
    }
    for label in labels {
        let new = around.fresh(&label);
        renames.push((label, new));
    }
    if !renames.is_empty() {
        rename(t, &inside, &renames);
    }
    t.iter_mut().for_each(|t| t.own = false);
    Ok(())
}

/// Whether the word at `i` reads a variable, as far as one can say.
fn reads_variable(t: &[Tok], inside: &[Option<usize>], i: usize) -> bool {
    let is_label = seen(next(t, i), &[":"])
        && seen(before(t, i), &["{", ","])
        && inside[i].is_some_and(|open| t[open].is("{"));
    let is_argument = seen(next(t, i), &["="])
        && seen(before(t, i), &[",", "("])
        && inside[i].is_some_and(|open| open > 0 && t[open - 1].is("!"));
    let is_quoted = inside[i].is_some_and(|open| open > 1 && t[open - 2].is("stringify"));
    !is_label
        && !is_argument
        && !is_quoted
        && !seen(next(t, i), &["::", "!"])
        && !seen(before(t, i), &[".", "::", "fn", "mod", "use", "macro_rules"])
}

fn check_free(
    t: &[Tok],
    all: &[(usize, bool)],
    own: &[(String, bool)],
    visible: &HashSet<String>,
) -> Result<(), String> {
    let inside = brackets(t);
    let given: HashSet<&str> = all
        .iter()
        .filter(|(i, _)| !t[*i].own)
        .map(|(i, _)| &*t[*i].s)
        .collect();
    let hidden = (0..t.len()).find(|&i| {
        t[i].own
            && may_be_variable(&t[i])
            && (visible.contains(&*t[i].s) || given.contains(&*t[i].s))
            && !own.iter().any(|(name, _)| *name == t[i].s)
            && reads_variable(t, &inside, i)
    });
    match hidden {
        None => Ok(()),
        Some(i) => Err(format!(
            "it says `{0}`, which is what bears that name where the macro is written, and another `{0}` hides it where it is called; give one of the two another name",
            t[i].s
        )),
    }
}

fn rename(t: &mut Vec<Tok>, inside: &[Option<usize>], renames: &[(String, String)]) {
    let changed: Vec<Option<String>> = (0..t.len())
        .map(|i| {
            let tok = &t[i];
            if !tok.own {
                return None;
            }
            if is_template(t, inside, i) {
                let text = renames.iter().fold(tok.s.to_string(), |text, (old, new)| {
                    renamed_in_text(&text, old, new)
                });
                return (text != tok.s).then_some(text);
            }
            let (_, new) = renames.iter().find(|(old, _)| tok.s == *old.as_str())?;
            if tok.k == K::Life {
                return Some(new.clone());
            }
            if !tok.is_word() || !reads_variable(t, inside, i) {
                return None;
            }
            let is_short = inside[i].is_some_and(|open| holds_fields(t, open))
                && seen(before(t, i), &["{", ","])
                && seen(next(t, i), &[",", "}"]);
            Some(match is_short {
                true => format!("{}: {new}", tok.s),
                false => new.clone(),
            })
        })
        .collect();
    for (tok, new) in t.iter_mut().zip(changed) {
        if let Some(new) = new {
            tok.s = Cow::Owned(new);
        }
    }
}
