//! `use lib::Type;` for a module or a package of the program. There are no imports in
//! Graft, so it is read as what it stands for: `Type` is `lib::Type` in all of the file,
//! and that is what `graft fmt` writes.

use std::collections::HashMap;
use std::mem;

use crate::lexer::{SyntaxError, Token, T};
use crate::template;

use crate::ast::{Kind, Node, Span};

/// Where an import cannot come from: what belongs to Rust is skipped elsewhere.
const OF_RUST: [&str; 3] = ["std", "core", "alloc"];

/// What a path to something in the same program starts with. Modules are not inside of each
/// other here, so it says nothing.
const HERE: [&str; 3] = ["self", "super", "crate"];

fn word(t: Option<&Token>) -> Option<&str> {
    match t.map(|t| &t.t) {
        Some(T::Ident(w)) => Some(w),
        _ => None,
    }
}

/// Whether an import starts at `at`: `use` and a path that begins with a module.
fn starts_import(toks: &[Token], at: usize) -> bool {
    let begins_item = at.checked_sub(1).is_none_or(|before| {
        matches!(toks[before].t, T::Semi | T::RBrace | T::RBracket)
            || word(toks.get(before)) == Some("pub")
    });
    if !begins_item || word(toks.get(at)) != Some("use") {
        return false;
    }
    let path = word(toks.get(at + 1)).unwrap_or_default();
    let first = path.split("::").next().unwrap_or_default();
    if !HERE.contains(&first) {
        return first.starts_with(|c: char| c.is_ascii_lowercase()) && !OF_RUST.contains(&first);
    }
    // `use super::*;` and `use self::Kind::*;` name nothing in another module.
    let end = toks[at..].iter().position(|t| t.t == T::Semi);
    let has_star = toks[at..at + end.unwrap_or(0)]
        .iter()
        .any(|t| t.t == T::Star);
    let parts = path
        .split("::")
        .filter(|p| !p.is_empty() && !HERE.contains(p));
    let last = parts.last().unwrap_or_default();
    !has_star || last.starts_with(|c: char| c.is_ascii_lowercase())
}

/// The names an import gives, each with what it stands for. `toks` is what stands between
/// `use` and `;`.
fn names(toks: &[Token]) -> Result<Vec<(String, String)>, String> {
    let glob = "there is no `use ..::*` for a module or a package; write the names, or `module::name` where one is used";
    let odd = || "write `use module::name;` or `use module::{first, second};`".to_string();
    let mut all = Vec::new();
    let mut prefix: Vec<String> = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut alias: Option<String> = None;
    let mut inside = false;
    let mut after_as = false;
    let mut finish = |prefix: &[String], path: &mut Vec<String>, alias: &mut Option<String>| {
        let mut full = prefix.to_vec();
        full.append(path);
        let short = alias.take();
        // `{self, Type}`: the module is there by its name anyway.
        if full.last().is_some_and(|l| l == "self") {
            return;
        }
        let here = full
            .iter()
            .take_while(|p| HERE.contains(&p.as_str()))
            .count();
        full.drain(..here);
        if let Some(last) = full.last().cloned().filter(|_| full.len() > 1) {
            all.push((short.unwrap_or(last), full.join("::")));
        }
    };
    for t in toks {
        match &t.t {
            T::Ident(w) if w == "as" => after_as = true,
            T::Ident(w) if after_as => {
                alias = Some(w.clone());
                after_as = false;
            }
            T::Ident(w) => path.extend(w.split("::").filter(|p| !p.is_empty()).map(String::from)),
            T::Colon => {}
            T::LBrace if !inside => {
                prefix = mem::take(&mut path);
                inside = true;
            }
            T::Comma if inside => finish(&prefix, &mut path, &mut alias),
            T::RBrace if inside => {
                finish(&prefix, &mut path, &mut alias);
                prefix.clear();
                inside = false;
            }
            T::Star => return Err(glob.to_string()),
            _ => return Err(odd()),
        }
    }
    finish(&prefix, &mut path, &mut alias);
    Ok(all)
}

/// The first name of a path such as `name`, `name::more` or `name.field`.
fn head(path: &str) -> &str {
    let end = path.find(['.', ':']).unwrap_or(path.len());
    &path[..end]
}

/// Whether the file makes something of its own of the name at `at`, so that it could not
/// be told which one is meant.
fn is_bound(toks: &[Token], at: usize) -> bool {
    let before = at.checked_sub(1).map(|i| &toks[i].t);
    let after = toks.get(at + 1).map(|t| &t.t);
    // `let Item { name, .. } = x;` takes one apart.
    let is_pattern =
        matches!(before, Some(T::Let | T::For)) && matches!(after, Some(T::LBrace | T::LParen));
    let declares = !is_pattern
        && matches!(
            before,
            Some(T::Let | T::Mut | T::For | T::Fn | T::Struct | T::Enum | T::Const)
        );
    let typed = after == Some(&T::Colon) && toks.get(at + 2).is_some_and(|t| t.t != T::Colon);
    let of_lambda = matches!(
        (before, after),
        (Some(T::Pipe), Some(T::Pipe | T::Comma)) | (Some(T::Comma), Some(T::Pipe))
    );
    declares || typed || of_lambda
}

/// The text of a literal with the imported names in its `{..}` written out.
fn in_template(text: &str, known: &HashMap<String, String>) -> Option<String> {
    let span = Span {
        file: 0,
        start: 0,
        end: 0,
    };
    // Only what is read as values is changed; all other braces are text.
    template::filled(&Node::new(Kind::Str, text, vec![]).at(span))?;
    let is_name = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut name = String::new();
    // Depth of braces, and whether the hole is past its `:` or inside of a string.
    let (mut depth, mut spec, mut quoted) = (0usize, false, false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if depth > 0 && !spec && !quoted && is_name(c) {
            name.push(c);
            continue;
        }
        if !name.is_empty() {
            let of_other = out.ends_with('.') || out.ends_with("::");
            out.push_str(match known.get(&name) {
                Some(full) if !of_other => full,
                _ => &name,
            });
            name.clear();
        }
        out.push(c);
        match c {
            '"' if depth > 0 => quoted = !quoted,
            '{' | '}' if depth == 0 && chars.peek() == Some(&c) => out.extend(chars.next()),
            '{' if !quoted => depth += 1,
            '}' if !quoted => {
                depth = depth.saturating_sub(1);
                spec = false;
            }
            ':' if depth > 0 && !quoted => match chars.peek() {
                Some(':') => out.extend(chars.next()),
                _ => spec = true,
            },
            _ => {}
        }
    }
    Some(out)
}

/// Names that several modules of Rust's library give to different things, so that the import says
/// which one is meant: `use std::io::{Error, Result};`.
const OF_SEVERAL: [&str; 4] = [
    "std::io::Error",
    "std::io::Result",
    "std::fmt::Error",
    "std::fmt::Result",
];

/// Whether the word at `at` is a name that is declared there: `type Error = ..;` in an `impl`, or
/// a variant of an `enum`, whose body begins at `body`.
fn is_declared(toks: &[Token], at: usize, body: Option<usize>) -> bool {
    let before = at.checked_sub(1).map(|i| &toks[i].t);
    if matches!(before, Some(T::Ident(w)) if w == "type") {
        return true;
    }
    let Some(body) = body else {
        return false;
    };
    let mut depth = 0;
    for t in &toks[body..at] {
        match t.t {
            T::LBrace | T::LParen | T::LBracket | T::Lt => depth += 1,
            T::RBrace | T::RParen | T::RBracket | T::Gt => depth -= 1,
            _ => {}
        }
        // The body is over.
        if depth == 0 {
            return false;
        }
    }
    depth == 1 && matches!(before, Some(T::LBrace | T::Comma | T::RBracket))
}

/// `use std::collections::VecDeque as Queue;`: writes what such a name stands for wherever the
/// file has it.
fn without_other_names(toks: &mut [Token]) {
    let mut known: HashMap<String, String> = HashMap::new();
    let mut imports = Vec::new();
    for at in 0..toks.len() {
        let path = word(toks.get(at)).filter(|w| *w == "use");
        let path = path.and_then(|_| word(toks.get(at + 1)));
        let first = path.map(|p| p.split("::").next().unwrap_or_default());
        if !first.is_some_and(|f| OF_RUST.contains(&f)) {
            continue;
        }
        let rest = &toks[at + 1..];
        let ends = |t: &&Token| !matches!(t.t, T::Semi | T::Eof);
        let import = &rest[..rest.iter().take_while(ends).count()];
        let is_one = |t: &Token| {
            let last = word(Some(t)).map(|w| w.rsplit("::").next().unwrap_or(w));
            matches!(last, Some("as" | "Error" | "Result"))
        };
        if !import.iter().any(is_one) {
            continue;
        }
        imports.push(at..at + 1 + import.len());
        for (short, full) in names(import).unwrap_or_default() {
            let last = full.rsplit("::").next().unwrap_or(&full);
            if OF_SEVERAL.contains(&&*full) {
                known.insert(short, full["std::".len()..].to_string());
            } else if short != last && short != "_" {
                let collection = full.strip_prefix("std::collections::");
                let full = collection.unwrap_or(&full).to_string();
                known.insert(short, full);
            }
        }
    }
    if known.is_empty() {
        return;
    }
    let mut body = None;
    for i in 0..toks.len() {
        if toks[i].t == T::Enum {
            body = toks[i..].iter().position(|t| t.t == T::LBrace);
            body = body.map(|from| i + from);
        }
        let T::Ident(path) = &toks[i].t else {
            continue;
        };
        if is_declared(toks, i, body.filter(|from| *from < i)) {
            continue;
        }
        let after_dot = i > 0 && toks[i - 1].t == T::Dot;
        if after_dot || imports.iter().any(|r| r.contains(&i)) {
            continue;
        }
        let name = head(path);
        if let Some(full) = known.get(name) {
            let written = format!("{full}{}", &path[name.len()..]);
            toks[i].t = T::Ident(written);
        }
    }
}

/// Takes the imports out of the tokens and writes every name they give as what it
/// stands for.
pub(super) fn bring_in(toks: &mut Vec<Token>) -> Vec<SyntaxError> {
    without_other_names(toks);
    let mut errors = Vec::new();
    // Almost no file has one.
    if !(0..toks.len()).any(|i| starts_import(toks, i)) {
        return errors;
    }
    let mut known: HashMap<String, String> = HashMap::new();
    let mut kept: Vec<Token> = Vec::with_capacity(toks.len());
    let mut comments = Vec::new();
    let mut at = 0;
    while at < toks.len() {
        if !starts_import(toks, at) {
            let mut t = toks[at].clone();
            if !comments.is_empty() {
                comments.append(&mut t.comments);
                t.comments = mem::take(&mut comments);
            }
            kept.push(t);
            at += 1;
            continue;
        }
        let end = (at..toks.len()).find(|i| matches!(toks[*i].t, T::Semi | T::Eof));
        let end = end.unwrap_or(toks.len() - 1);
        match names(&toks[at + 1..end]) {
            Ok(all) => known.extend(all),
            Err(msg) => errors.push(SyntaxError {
                code: "E0002",
                msg,
                start: toks[at].start,
                end: toks[end].end,
            }),
        }
        if kept.last().is_some_and(|t| word(Some(t)) == Some("pub")) {
            comments.extend(kept.pop().map(|t| t.comments).unwrap_or_default());
        }
        for t in &toks[at..=end] {
            comments.extend(t.comments.iter().cloned());
        }
        at = if toks[end].t == T::Eof { end } else { end + 1 };
    }
    for i in 0..kept.len() {
        match &kept[i].t {
            T::Ident(path) => {
                let name = head(path);
                let Some(full) = known.get(name) else {
                    continue;
                };
                // `x.name` is a method or a field.
                if i > 0 && kept[i - 1].t == T::Dot {
                    continue;
                }
                if path == name && is_bound(&kept, i) {
                    errors.push(SyntaxError {
                        code: "E0002",
                        msg: format!(
                            "`{name}` is imported by `use` and is also the name of something in this file; leave out the `use` and write `{full}` where that is meant"
                        ),
                        start: kept[i].start,
                        end: kept[i].end,
                    });
                    continue;
                }
                let written = format!("{full}{}", &path[name.len()..]);
                kept[i].t = T::Ident(written);
            }
            T::Str(text) if text.contains('{') => {
                if let Some(written) = in_template(text, &known) {
                    kept[i].t = T::Str(written);
                }
            }
            _ => {}
        }
    }
    *toks = kept;
    errors
}

#[cfg(test)]
mod tests {
    use crate::parser::parse_file;
    use crate::printer::print_file;

    fn read(src: &str) -> String {
        let parsed = parse_file(src, 0).unwrap_or_else(|e| panic!("{src}: {e:?}"));
        print_file(&parsed.items, &[])
    }

    #[test]
    fn what_is_imported_is_written_out() {
        let given = "use lib::{Point, area, LIMIT};\nuse lib::json::parse as read;\n\nfn main() { let p: Point = Point { x: LIMIT }; print(\"{area(p)} {p.x:>4} {read(2)} {{area}}\", area(p).read()); }\n";
        let want = "fn main() {\n    let p: lib::Point = lib::Point { x: lib::LIMIT };\n    print(\"{lib::area(p)} {p.x:>4} {lib::json::parse(2)} {{area}}\", lib::area(p).read());\n}\n";
        let got = read(given);
        assert_eq!(got, read(want), "{got}");
    }

    /// Before the end of a `let` its name is still the function, and behind it the variable.
    #[test]
    fn a_variable_can_have_the_name_of_what_is_imported() {
        for (body, want) in [
            (
                "fn main() { let area = area(1); print(area); }",
                "fn main() {\n    let area = lib::area(1);\n    print(area);\n}\n",
            ),
            (
                "fn f(area: i64) -> i64 { area }",
                "fn f(area: i64) -> i64 { area }\n",
            ),
            (
                "fn main() { g(|area| area + 1); area(2); }",
                "fn main() {\n    g(|area| area + 1);\n    lib::area(2);\n}\n",
            ),
        ] {
            assert_eq!(read(&format!("use lib::area;\n{body}\n")), want);
        }
        assert!(parse_file("use lib::*;\nfn main() {}\n", 0).is_err());
    }
}
