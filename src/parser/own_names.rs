//! Names of a program that are words of the language here: `ok`, `err`, `some` and `none`.
//!
//! Rust tells `None` from a variable `none` by the capital letter. Here the variants are written
//! small, so a file that has both says the variants by their whole names, `option::none` and
//! `result::ok(x)`, which no variable can stand in for. A file is read that way when it writes a
//! variant with a capital letter or by its whole name: then the small words are names of the
//! program wherever it writes them. While such a file is read, its own names bear a mark, so
//! that nothing which looks for a variant takes one of them for it.

use crate::ast::{Kind, Node};
use crate::lexer::{SyntaxError, Token, T};

/// The four words, each with the whole name of the variant.
const WORDS: [(&str, &str); 4] = [
    ("some", "option::some"),
    ("none", "option::none"),
    ("ok", "result::ok"),
    ("err", "result::err"),
];

/// What a name of the program ends in while its file is read.
const MARK: &str = "__own";

fn is_word(name: &str) -> bool {
    WORDS.iter().any(|(word, _)| *word == name)
}

/// Whether a name is a variant as Rust writes it, or by its whole name.
fn is_variant_for_sure(name: &str) -> bool {
    // An enum of the program can have a variant `None` as well: `Out::None`.
    let of_rust = match name.rsplit_once("::") {
        Some((owner, last)) => match owner.rsplit("::").next() {
            Some("Option") => matches!(last, "Some" | "None"),
            Some("Result") => matches!(last, "Ok" | "Err"),
            _ => false,
        },
        None => matches!(name, "Some" | "None" | "Ok" | "Err"),
    };
    of_rust || WORDS.iter().any(|(_, whole)| *whole == name)
}

/// Whether a file writes a variant of `Option` or `Result` so that it can be nothing else. An
/// enum of the program may declare a `None` of its own, which says nothing about them.
fn says_variants(toks: &[Token]) -> bool {
    let mut open = 0;
    let mut in_enum = false;
    // A type of the program can be called `Err` too, as in `Result<i64, Err>`: the variant is
    // called, has types after it or is given to a function.
    let is_value = |i: usize| {
        let before = i.checked_sub(1).map(|at| &toks[at].t);
        let after = toks.get(i + 1).map(|t| &t.t);
        matches!(after, Some(T::LParen | T::Colon))
            || matches!(before, Some(T::LParen | T::Comma))
                && matches!(after, Some(T::RParen | T::Comma))
    };
    let is_variant = |name: &str, i: usize| {
        let can_be_type = matches!(name, "Some" | "Ok" | "Err");
        is_variant_for_sure(name) && (!can_be_type || is_value(i))
    };
    for (i, t) in toks.iter().enumerate() {
        match &t.t {
            T::Enum => (open, in_enum) = (0, true),
            T::LBrace if in_enum => open += 1,
            T::RBrace if in_enum => {
                open -= 1;
                in_enum = open > 0;
            }
            T::Ident(w) if !in_enum && is_variant(w, i) => return true,
            _ => {}
        }
    }
    false
}

/// Marks the names of the program among the tokens of a file. Returns whether there are any,
/// so that `tell_apart` has something to do.
pub(super) fn mark(toks: &mut [Token]) -> bool {
    if !says_variants(toks) {
        return false;
    }
    let mut found = false;
    // How many braces are open, and whether the outermost ones are those of an `impl` or a
    // `trait`: a function in there is called with a dot or by the name of its type.
    let (mut open, mut of_type, mut in_type) = (0, false, false);
    for i in 0..toks.len() {
        let better = match &toks[i].t {
            T::LBrace => {
                open += 1;
                in_type |= std::mem::take(&mut of_type) && open == 1;
                None
            }
            T::RBrace => {
                open -= 1;
                in_type &= open > 0;
                None
            }
            T::Ident(w) if open == 0 && matches!(w.as_str(), "impl" | "trait") => {
                of_type = true;
                None
            }
            T::Ident(w) => {
                let before = i.checked_sub(1).map(|at| &toks[at].t);
                let is_called = toks.get(i + 1).is_some_and(|t| t.t == T::LParen);
                let how = Around {
                    after_dot: before == Some(&T::Dot),
                    is_called,
                    is_function: before == Some(&T::Fn) && in_type,
                };
                marked(w, how).map(T::Ident)
            }
            T::Str(text) if text.contains('{') => marked_in_text(text).map(T::Str),
            _ => None,
        };
        if let Some(better) = better {
            toks[i].t = better;
            found = true;
        }
    }
    found
}

/// What stands around a name.
#[derive(Clone, Copy)]
struct Around {
    after_dot: bool,
    is_called: bool,
    /// It is declared as a function of a type.
    is_function: bool,
}

/// A path such as `err.kind` with the mark after each part that is one of the four words and a
/// name of the program: a variable, a field or a function. `value.ok()` is what the library has
/// for the value. `None` when nothing changes.
fn marked(path: &str, how: Around) -> Option<String> {
    if path.contains("::") || how.is_function || !path.split('.').any(is_word) {
        return None;
    }
    let count = path.split('.').count();
    let mut out = String::with_capacity(path.len() + MARK.len());
    let mut changed = false;
    for (i, part) in path.split('.').enumerate() {
        if i > 0 {
            out.push('.');
        }
        out.push_str(part);
        let is_method = i + 1 == count && how.is_called && (i > 0 || how.after_dot);
        if is_word(part) && !is_method {
            out.push_str(MARK);
            changed = true;
        }
    }
    changed.then_some(out)
}

/// The same for what a text names between its braces.
fn marked_in_text(text: &str) -> Option<String> {
    if !WORDS.iter().any(|(word, _)| text.contains(word)) {
        return None;
    }
    let bytes = text.as_bytes();
    let is_part = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out = String::with_capacity(text.len() + MARK.len());
    let mut changed = false;
    let mut in_braces = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let starts_name = in_braces
            && (b.is_ascii_alphabetic() || b == b'_')
            && !(i > 0 && is_part(bytes[i - 1]));
        if !starts_name {
            match b {
                b'{' if bytes.get(i + 1) == Some(&b'{') => {
                    out.push('{');
                    i += 1;
                }
                b'{' => in_braces = true,
                b'}' => in_braces = false,
                _ => {}
            }
            // Only whole characters are copied: a name starts at a letter of ASCII.
            let end = (i + 1..=bytes.len())
                .find(|e| text.is_char_boundary(*e))
                .unwrap_or(bytes.len());
            out.push_str(&text[i..end]);
            i = end;
            continue;
        }
        let mut end = i;
        while end < bytes.len()
            && (is_part(bytes[end])
                || bytes[end] == b'.' && bytes.get(end + 1).is_some_and(|n| is_part(*n)))
        {
            end += 1;
        }
        let path = &text[i..end];
        let of_path = text[..i].ends_with("::") || text[end..].starts_with("::");
        let how = Around {
            after_dot: i > 0 && bytes[i - 1] == b'.',
            is_called: text[end..].trim_start().starts_with('('),
            is_function: false,
        };
        match marked(path, how).filter(|_| !of_path) {
            Some(better) => {
                out.push_str(&better);
                changed = true;
            }
            None => out.push_str(path),
        }
        i = end;
    }
    changed.then_some(out)
}

/// Gives the variants their whole names and takes the mark off the names of the program.
pub(super) fn tell_apart(items: &mut [Node]) -> Result<(), SyntaxError> {
    items.iter_mut().try_for_each(visit)
}

/// The name for a variable called `err` that stands alone before `=>`, where the word is the variant.
fn other_name(word: &str) -> String {
    format!("{word}_value")
}

/// `err => err` takes whatever is left into a new variable, which gets another name here, in the
/// whole arm. Left as it is when that name has a meaning in the arm, or there are more patterns.
fn name_what_is_left(arm: &mut Node) {
    let Some(first) = arm.kids.first() else {
        return;
    };
    let is_alone = first.kind == Kind::Pattern && first.kids.is_empty();
    let Some(word) = first.val.strip_suffix(MARK).filter(|w| is_word(w)) else {
        return;
    };
    let (marked, other) = (first.val.clone(), other_name(word));
    let is_one = arm.kids.iter().filter(|k| k.kind == Kind::Pattern).count() == 1;
    if is_alone && is_one && !arm.kids.iter().any(|k| mentions(k, &other)) {
        rename(arm, &marked, &other);
    }
}

fn mentions(n: &Node, name: &str) -> bool {
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    n.val.split(|c| !is_part(c)).any(|part| part == name)
        || n.kids.iter().any(|k| mentions(k, name))
}

/// Gives the variable `marked` another name wherever it stands; a field may be called the same.
fn rename(n: &mut Node, marked: &str, other: &str) {
    if !matches!(n.kind, Kind::FieldInit | Kind::Field) && n.val.contains(marked) {
        let mut out = String::with_capacity(n.val.len());
        for (i, part) in n.val.split(marked).enumerate() {
            if i > 0 {
                let is_field = out.ends_with(|c: char| c == '.' || c == '_' || c.is_alphanumeric());
                out.push_str(if is_field { marked } else { other });
            }
            out.push_str(part);
        }
        n.val = out;
    }
    for k in &mut n.kids {
        rename(k, marked, other);
    }
}

fn visit(n: &mut Node) -> Result<(), SyntaxError> {
    if n.kind == Kind::Arm {
        name_what_is_left(n);
    }
    if matches!(n.kind, Kind::Call | Kind::Var | Kind::Pattern) {
        // `ok::<i64, string>` has its types after it.
        let (name, types) = match n.val.find("::<") {
            Some(at) => n.val.split_at(at),
            None => (n.val.as_str(), ""),
        };
        if let Some((_, whole)) = WORDS.iter().find(|(word, _)| *word == name) {
            n.val = format!("{whole}{types}");
        }
    }
    if n.val.contains(MARK) {
        n.val = n.val.replace(MARK, "");
        // Alone before `=>` the word is the variant here, and for Rust a new variable that
        // takes whatever is left.
        if n.kind == Kind::Pattern && n.kids.is_empty() && is_word(&n.val) {
            return Err(SyntaxError {
                code: "E0009",
                msg: format!(
                    "`{0}` alone before `=>` is the variant here, not a new variable; give the variable another name, as in `other => ..`",
                    n.val
                ),
                start: n.span.start,
                end: n.span.end,
            });
        }
    }
    n.kids.iter_mut().try_for_each(visit)
}

/// An error says the names as the program writes them.
pub(super) fn unmark(errors: &mut [SyntaxError]) {
    for e in errors {
        if e.msg.contains(MARK) {
            e.msg = e.msg.replace(MARK, "");
        }
    }
}
