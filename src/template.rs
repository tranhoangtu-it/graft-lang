//! The templates of `print`, `format`, `panic` and `assert`: a string literal in
//! which every `{}` stands for one of the values that follow it. `{{` and `}}`
//! stand for the braces themselves.
//!
//! Between the braces may stand `:` and how to write the value: `{:8}` at least 8
//! characters wide, `{:<8}` and `{:>8}` with the value at the left or the right,
//! `{:08}` filled up with zeros, `{:.2}` with two digits after the point, `{:x}` as
//! a hexadecimal number. `{:?}` is the same as `{}`.
//!
//! `{name}` and `{point.x}` are read as well. In the tree, and so in the canonical
//! text, the value stands after the template like any other.

use crate::ast::{Kind, Node};
use crate::lexer::is_name;

/// How to write one value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spec {
    /// The least number of characters.
    pub width: u32,
    pub side: Side,
    /// Digits after the point.
    pub digits: Option<u32>,
    pub hex: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// Numbers at the right, everything else at the left.
    #[default]
    Natural,
    Left,
    Right,
    /// At the right, with zeros before it.
    Zeros,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Value(Spec),
}

/// A template before its placeholders are understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Raw {
    Text(String),
    /// What stands before the `:` and after it.
    Hole(String, String),
}

/// Widest value and most digits a template may ask for.
const MAX_WIDTH: u32 = 1000;
const MAX_DIGITS: u32 = 1000;

pub(crate) fn split(template: &str) -> Result<Vec<Raw>, String> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut rest = template.chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            '{' | '}' if rest.peek() == Some(&c) => {
                rest.next();
                text.push(c);
            }
            '}' => return Err("a `}` that closes nothing is written `}}`".to_string()),
            '{' => {
                let mut hole = String::new();
                loop {
                    match rest.next() {
                        Some('}') => break,
                        Some(c) if c != '{' && c != '\n' => hole.push(c),
                        _ => {
                            return Err(
                                "a `{` that is no placeholder `{}` is written `{{`".to_string()
                            )
                        }
                    }
                }
                if !text.is_empty() {
                    out.push(Raw::Text(std::mem::take(&mut text)));
                }
                let (name, spec) = hole.split_once(':').unwrap_or((&hole, ""));
                out.push(Raw::Hole(name.trim().to_string(), spec.to_string()));
            }
            c => text.push(c),
        }
    }
    if !text.is_empty() {
        out.push(Raw::Text(text));
    }
    Ok(out)
}

fn spec(s: &str) -> Option<Spec> {
    let mut spec = Spec::default();
    let mut s = s.trim_end_matches('?');
    if let Some(rest) = s.strip_prefix('<') {
        spec.side = Side::Left;
        s = rest;
    } else if let Some(rest) = s.strip_prefix('>') {
        spec.side = Side::Right;
        s = rest;
    }
    if spec.side == Side::Natural && s.starts_with('0') && s.len() > 1 {
        spec.side = Side::Zeros;
        s = &s[1..];
    }
    if let Some(rest) = s.strip_suffix('x') {
        spec.hex = true;
        s = rest;
    }
    let (width, digits) = match s.split_once('.') {
        Some((w, d)) => (w, Some(d)),
        None => (s, None),
    };
    if !width.is_empty() {
        spec.width = width.parse().ok().filter(|w| *w <= MAX_WIDTH)?;
    }
    if let Some(d) = digits {
        spec.digits = Some(d.parse().ok().filter(|d| *d <= MAX_DIGITS)?);
    }
    Some(spec)
}

pub fn parse(template: &str) -> Result<Vec<Piece>, String> {
    split(template)?
        .into_iter()
        .map(|raw| match raw {
            Raw::Text(t) => Ok(Piece::Text(t)),
            Raw::Hole(name, _) if !name.is_empty() => Err(format!(
                "a placeholder is `{{}}`, with its value after the template, or the name of a variable; `{{{name}}}` is neither"
            )),
            Raw::Hole(_, s) => spec(&s).map(Piece::Value).ok_or_else(|| {
                format!(
                    "unknown format `{{:{s}}}`; a placeholder is `{{}}`, `{{:8}}`, `{{:<8}}`, `{{:>8}}`, `{{:08}}`, `{{:.2}}` or `{{:x}}`"
                )
            }),
        })
        .collect()
}

/// Which argument of the builtin `function` is a template, if it is a literal.
fn template_of(function: &str) -> Option<usize> {
    match function {
        "print" | "eprint" | "format" | "panic" => Some(0),
        "assert" => Some(1),
        "assert_eq" => Some(2),
        _ => None,
    }
}

/// `"{name}"` is short for `"{}"` with `name` among the values: puts it there.
pub(crate) fn take_names_out(function: &str, args: &mut Vec<Node>) {
    let Some(at) = template_of(function).filter(|at| *at < args.len()) else {
        return;
    };
    let template = &args[at];
    if template.kind != Kind::Str || !template.val.contains('{') {
        return;
    }
    let raw = split(&template.val).unwrap_or_default();
    let is_path = |name: &str| name.split('.').all(is_name);
    let named = |r: &Raw| matches!(r, Raw::Hole(name, _) if is_path(name));
    if !raw.iter().any(named) {
        return;
    }
    let mut text = String::new();
    let mut values = Vec::new();
    let mut given = args[at + 1..].iter();
    for r in &raw {
        let (name, spec) = match r {
            Raw::Text(t) => {
                text.push_str(&escape(t));
                continue;
            }
            Raw::Hole(name, spec) => (name, spec),
        };
        if is_path(name) {
            values.push(Node::new(Kind::Var, name.clone(), vec![]).at(template.span));
        } else if name.is_empty() {
            let Some(value) = given.next() else {
                return;
            };
            values.push(value.clone());
        } else {
            return;
        }
        text.push_str(&match spec.as_str() {
            "" => "{}".to_string(),
            spec => format!("{{:{spec}}}"),
        });
    }
    values.extend(given.cloned());
    args.truncate(at + 1);
    args[at].val = text;
    args.extend(values);
}

/// The template and the names in it when `text`, which is none, seems to be meant as
/// one: it holds `{name}` for a name that `is_known`. Braces that hold anything else
/// are doubled. A text that is nothing but `{name}` is one to search for.
pub(crate) fn meant(text: &str, is_known: impl Fn(&str) -> bool) -> Option<(String, Vec<String>)> {
    let mut template = String::new();
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let (before, from) = rest.split_at(open);
        template.push_str(&escape(before));
        let name = from[1..].split_once('}').map(|(name, _)| name);
        match name.filter(|n| n.split('.').all(is_name) && is_known(n)) {
            Some(name) => {
                template.push_str("{}");
                names.push(name.to_string());
                rest = &from[name.len() + 2..];
            }
            None => {
                template.push_str("{{");
                rest = &from[1..];
            }
        }
    }
    template.push_str(&escape(rest));
    (!names.is_empty() && template != "{}").then_some((template, names))
}

/// The template that stands for `text` itself.
pub(crate) fn escape(text: &str) -> String {
    text.replace('{', "{{").replace('}', "}}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_names_variables_is_meant_as_a_template() {
        let known = |n: &str| ["word", "p.x"].contains(&n);
        let found = |t: &str| meant(t, known).map(|(t, names)| (t, names.join(" ")));
        let is = |t: &str, names: &str| Some((t.to_string(), names.to_string()));
        assert_eq!(
            found("no `{word}` at {p.x}"),
            is("no `{}` at {}", "word p.x")
        );
        assert_eq!(found("{\"id\": {word}}"), is("{{\"id\": {}}}", "word"));
        assert_eq!(found("{word}"), None);
        assert_eq!(found("{other} {} {"), None);
    }

    #[test]
    fn placeholders_and_braces_are_told_apart() {
        assert_eq!(
            parse("a {} b {{c}}"),
            Ok(vec![
                Piece::Text("a ".to_string()),
                Piece::Value(Spec::default()),
                Piece::Text(" b {c}".to_string()),
            ])
        );
        assert_eq!(parse(""), Ok(vec![]));
        for bad in ["{", "}", "{x}", "{:y}", "{:.1001}", "a } b", "{{}"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert_eq!(
            split(&escape("{a} }")),
            Ok(vec![Raw::Text("{a} }".to_string())])
        );
    }

    #[test]
    fn formats_are_read() {
        let one = |s: &str| match parse(s).as_deref() {
            Ok([Piece::Value(spec)]) => *spec,
            other => panic!("{s}: {other:?}"),
        };
        assert_eq!(one("{:?}"), Spec::default());
        assert_eq!((one("{:8}").width, one("{:8}").side), (8, Side::Natural));
        assert_eq!((one("{:<5}").width, one("{:<5}").side), (5, Side::Left));
        assert_eq!((one("{:>5}").width, one("{:>5}").side), (5, Side::Right));
        assert_eq!((one("{:08}").width, one("{:08}").side), (8, Side::Zeros));
        assert_eq!((one("{:8.3}").width, one("{:8.3}").digits), (8, Some(3)));
        assert!(one("{:x}").hex && one("{:02x}").width == 2);
        assert_eq!(one("{:0}").width, 0);
    }
}
