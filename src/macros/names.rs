//! The variables a macro makes are its own: a `let x` in its text is not the `x` of the
//! arguments, nor one of the function that calls it. Every token knows which call wrote it, and
//! where two variables of one name would meet, that of the macro gets another name.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use super::rules::Macro;
use super::tokens::{close_of, is_reserved, open_of, Tok, K};

/// Whether a word can be the name of a variable. Those of types and constants start with a
/// great letter.
fn may_be_variable(t: &Tok) -> bool {
    t.is_word()
        && t.s != "_"
        && !is_reserved(&t.s)
        && t.s.starts_with(|c: char| c.is_lowercase() || c == '_')
        && !crate::types::BUILTIN_TYPES.contains(&&*t.s)
        && !matches!(&*t.s, "str" | "usize" | "isize" | "char")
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

/// Where the `{ .. }` ends that comes next, in which the variables before it live.
fn body_end(t: &[Tok], from: usize) -> usize {
    let open = until(t, from, &["{", ";"]);
    match t.get(open) {
        Some(tok) if tok.is("{") => close_of(t, open).unwrap_or(t.len()),
        _ => from,
    }
}

/// The places where a variable gets its name, each with whether a `let` does it as a statement.
/// Where it ends to live is said unless that is with the block around.
fn made(t: &[Tok]) -> Vec<(usize, bool, Option<usize>)> {
    let inside = brackets(t);
    let mut out = Vec::new();
    let mut pattern = |from: usize, to: usize, by_let: bool, ends: Option<usize>| {
        for i in from..to.min(t.len()) {
            let is_label = seen(next(t, i), &[":"])
                && inside[i].is_some_and(|open| open >= from && t[open].is("{"));
            let is_name = may_be_variable(&t[i])
                && !is_label
                && !seen(next(t, i), &["(", "{", "::", "!"])
                && !seen(before(t, i), &[".", "::"]);
            if is_name {
                out.push((i, by_let, ends));
            }
        }
    };
    for (i, tok) in t.iter().enumerate() {
        match (tok.k, &*tok.s) {
            (K::Word, "let") => {
                let to = until(t, i + 1, &["=", ":", ";", "else"]);
                match seen(before(t, i), &["if", "while", "&&"]) {
                    true => pattern(i + 1, to, false, Some(body_end(t, to))),
                    false => pattern(i + 1, to, true, None),
                }
            }
            (K::Word, "for") => {
                let end = until(t, i + 1, &["in", "{", ";", ","]);
                if t.get(end).is_some_and(|t| t.is("in")) {
                    pattern(i + 1, end, false, Some(body_end(t, end)));
                }
            }
            (K::Punct, "=>") => {
                let from = arm_start(t, i);
                let ends = match t.get(i + 1).is_some_and(|t| t.is("{")) {
                    true => close_of(t, i + 1).unwrap_or(t.len()),
                    false => until(t, i + 1, &[","]),
                };
                pattern(from, until(t, from, &["if", "=>"]), false, Some(ends));
            }
            (K::Punct, "|") if starts_closure(t, i) => {
                let end = until(t, i + 1, &["|"]);
                let ends = until(t, end + 1, &[",", ";"]);
                parameters(t, i + 1, end, false, |a, b| {
                    pattern(a, b, false, Some(ends))
                });
            }
            (K::Word, "fn") => {
                // Past the name and its types.
                let open = until(t, i + 1, &["(", "{", ";"]);
                if t.get(open).is_some_and(|t| t.is("(")) {
                    let end = close_of(t, open).unwrap_or(open);
                    let ends = body_end(t, end + 1);
                    parameters(t, open + 1, end, true, |a, b| {
                        pattern(a, b, false, Some(ends))
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// The names of parameters. Those of a function all have a type: a part without one is the rest
/// of `Cow<'a, T>`.
fn parameters(
    t: &[Tok],
    from: usize,
    to: usize,
    have_types: bool,
    mut pattern: impl FnMut(usize, usize),
) {
    let mut i = from;
    while i < to {
        let end = until(&t[..to], i, &[","]);
        let name = until(&t[..end], i, &[":"]);
        if name < end || !have_types {
            pattern(i, name);
        }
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
        let rest = part.strip_prefix(old).filter(|r| r.starts_with([':', '}']));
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

/// One time that a macro was written out. The tokens of its text bear its number, those of the
/// file 0.
pub(super) struct Mark<'s> {
    pub(super) of: Rc<Macro<'s>>,
    /// Whose text the macro was defined in.
    pub(super) within: u32,
    /// Where its definition ends in the file, 0 if it is not there.
    pub(super) defined: usize,
    /// It is one of this file.
    pub(super) is_of_file: bool,
}

/// A variable: its name and whose it is.
type Name = (String, u32);

/// What there is around a call that matters for names.
pub(super) struct Around<'a, 's> {
    pub(super) marks: &'a [Mark<'s>],
    /// How often each word stands in the file.
    pub(super) words: &'a mut HashMap<String, usize>,
    /// What it stands for are statements among those of the caller.
    pub(super) is_open: bool,
    /// The variables that got their names between a place in the file and the call, or in the
    /// function that calls, and that can be seen there.
    pub(super) visible: &'a dyn Fn(usize) -> HashSet<String>,
}

impl Around<'_, '_> {
    fn mark(&self, number: u32) -> Option<&Mark<'_>> {
        self.marks.get((number as usize).checked_sub(1)?)
    }

    /// Whether a word of the text of a macro stands anywhere else in the file.
    fn is_elsewhere(&self, (name, mark): &Name) -> bool {
        let all = self.words.get(name).copied().unwrap_or(0);
        let own = self.mark(*mark).filter(|m| m.is_of_file);
        let own = own.map_or(0, |m| m.of.words.iter().filter(|w| *w == name).count());
        all > own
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

    /// The variable a name in the text of a macro stands for: its own, or one where the macro
    /// is defined. Otherwise the last macro that was asked.
    fn resolve<T>(&self, name: &str, mark: u32, known: &BTreeMap<Name, T>) -> Result<Name, u32> {
        let mut at = mark;
        loop {
            let key = (name.to_string(), at);
            if known.contains_key(&key) {
                return Ok(key);
            }
            match self.mark(at).map(|m| m.within) {
                Some(within) if within != 0 => at = within,
                _ => return Err(at),
            }
        }
    }
}

/// One place where a variable gets its name, and where it is no more.
struct Place {
    at: usize,
    ends: usize,
    /// It is a statement among those of the caller.
    leaks: bool,
}

impl Place {
    fn holds(&self, at: usize) -> bool {
        self.at <= at && at < self.ends
    }
}

/// Every place where a variable gets its name, with the end of the block it lives in.
pub(super) fn variables(t: &[Tok]) -> Vec<(usize, bool, usize)> {
    let inside = brackets(t);
    let ends_of = |at: usize| {
        // Out of the brackets of its own pattern.
        let mut around = inside[at];
        while let Some(open) = around.filter(|open| !t[*open].is("{") || holds_fields(t, *open)) {
            around = inside[open];
        }
        let end = around.and_then(|open| close_of(t, open));
        end.unwrap_or(t.len())
    };
    let all = made(t).into_iter();
    all.map(|(at, by_let, ends)| (at, by_let, ends.unwrap_or_else(|| ends_of(at))))
        .collect()
}

/// Gives the variables of the macros names of their own where they need them. An error is about
/// a variable that a macro finds where it is written, and another one hides where it is called.
pub(super) fn keep_apart(t: &mut [Tok], around: &mut Around) -> Result<(), String> {
    let inside = brackets(t);
    let mut known: BTreeMap<Name, Vec<Place>> = BTreeMap::new();
    let mut add = |at: usize, ends: usize, leaks: bool| {
        let key = (t[at].s.to_string(), t[at].mark);
        known
            .entry(key)
            .or_default()
            .push(Place { at, ends, leaks });
    };
    for (at, by_let, ends) in variables(t) {
        add(at, ends, around.is_open && by_let && ends == t.len());
    }
    for i in 0..t.len() {
        if t[i].k == K::Life && seen(next(t, i), &[":"]) {
            add(i, t.len(), false);
        }
    }
    // Where every name stands that can be one of a variable.
    let mut places: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, tok) in t.iter().enumerate() {
        match tok.k {
            K::Life => places.entry(&tok.s).or_default().push(i),
            K::Word if !seen(before(t, i), &[".", "::"]) => {
                places.entry(&tok.s).or_default().push(i);
            }
            K::Lit if tok.is_text() => {
                names_in_text(&tok.s).for_each(|name| places.entry(name).or_default().push(i));
            }
            _ => {}
        }
    }
    check_free(t, &inside, &known, around)?;
    let meets = |(name, mark): &Name, place: &Place| {
        let all = places.get(name.as_str()).into_iter().flatten();
        let mut inner = all.filter(|j| **j > place.at && **j < place.ends);
        inner.any(|&j| {
            // One that is hidden by a variable of its own in here is safe.
            let own = known.get(&(name.clone(), t[j].mark));
            let is_hidden = |p: &Place| p.at > place.at && p.holds(j);
            t[j].mark != *mark && !own.is_some_and(|all| all.iter().any(is_hidden))
        })
    };
    let mut renames: BTreeMap<Name, String> = BTreeMap::new();
    for (key, all) in known.iter().filter(|(key, _)| key.1 != 0) {
        let leaks = all.iter().any(|p| p.leaks) && around.is_elsewhere(key);
        if leaks || all.iter().any(|place| meets(key, place)) {
            renames.insert(key.clone(), around.fresh(&key.0));
        }
    }
    if !renames.is_empty() {
        let changed: Vec<Option<String>> = (0..t.len())
            .map(|i| renamed(t, &inside, i, &known, &renames, around))
            .collect();
        for (tok, new) in t.iter_mut().zip(changed) {
            if let Some(new) = new {
                tok.s = Cow::Owned(new);
                tok.at = None;
            }
        }
    }
    Ok(())
}

/// Whether it is in `#[ .. ]`.
fn in_attribute(t: &[Tok], inside: &[Option<usize>], i: usize) -> bool {
    let mut around = inside[i];
    while let Some(open) = around {
        if t[open].is("[") && seen(before(t, open), &["#"]) {
            return true;
        }
        around = inside[open].filter(|_| !t[open].is("{"));
    }
    false
}

/// Whether the word at `i` reads a variable, as far as one can say.
fn reads_variable(t: &[Tok], inside: &[Option<usize>], i: usize) -> bool {
    let is_label = seen(next(t, i), &[":"])
        && seen(before(t, i), &["{", ","])
        && inside[i].is_some_and(|open| t[open].is("{"));
    let is_argument = seen(next(t, i), &["="])
        && seen(before(t, i), &[",", "("])
        && inside[i].is_some_and(|open| open > 0 && t[open - 1].is("!"));
    !is_label
        && !is_argument
        && !in_attribute(t, inside, i)
        && !seen(next(t, i), &["::", "!"])
        && !seen(
            before(t, i),
            &[".", "::", "fn", "mod", "use", "macro_rules"],
        )
}

/// A name that a macro does not make is what bears it where the macro is written, so nothing
/// may hide that where it is called.
fn check_free(
    t: &[Tok],
    inside: &[Option<usize>],
    known: &BTreeMap<Name, Vec<Place>>,
    around: &Around,
) -> Result<(), String> {
    let mut visible: HashMap<usize, HashSet<String>> = HashMap::new();
    for (i, tok) in t.iter().enumerate().filter(|(_, t)| t.mark != 0) {
        if !may_be_variable(tok) || !reads_variable(t, inside, i) {
            continue;
        }
        let Err(last) = around.resolve(&tok.s, tok.mark, known) else {
            continue;
        };
        let given = known.get(&(tok.s.to_string(), 0));
        let is_given = given.is_some_and(|all| all.iter().any(|p| p.holds(i)));
        let mark = around.mark(last);
        let defined = mark.map_or(0, |m| m.defined);
        let seen = visible
            .entry(defined)
            .or_insert_with(|| (around.visible)(defined));
        if is_given || seen.contains(&*tok.s) {
            return Err(format!(
                "`{1}!` says `{0}`, which is what bears that name where the macro is written, and another `{0}` hides it where it is called; give one of the two another name",
                tok.s,
                mark.map_or("macro", |m| m.of.name.as_str())
            ));
        }
    }
    Ok(())
}

/// The new text of the token at `i`, if it is one of a variable that got another name.
fn renamed(
    t: &[Tok],
    inside: &[Option<usize>],
    i: usize,
    known: &BTreeMap<Name, Vec<Place>>,
    renames: &BTreeMap<Name, String>,
    around: &Around,
) -> Option<String> {
    let tok = &t[i];
    let new_of = |name: &str| {
        let key = around.resolve(name, tok.mark, known).ok()?;
        renames.get(&key)
    };
    if is_template(t, inside, i) {
        let mut names: Vec<&str> = known.keys().map(|(name, _)| name.as_str()).collect();
        names.dedup();
        let text = names
            .iter()
            .fold(tok.s.to_string(), |text, name| match new_of(name) {
                Some(new) => renamed_in_text(&text, name, new),
                None => text,
            });
        return (text != tok.s).then_some(text);
    }
    if tok.k == K::Life {
        return new_of(&tok.s).cloned();
    }
    if !tok.is_word() || !reads_variable(t, inside, i) {
        return None;
    }
    let new = new_of(&tok.s)?;
    let is_short = inside[i].is_some_and(|open| holds_fields(t, open))
        && seen(before(t, i), &["{", ","])
        && seen(next(t, i), &[",", "}"]);
    Some(match is_short {
        true => format!("{}: {new}", tok.s),
        false => new.clone(),
    })
}
