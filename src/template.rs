//! The templates of `print`, `format`, `panic` and `assert`: a string literal in
//! which every `{}` stands for one of the values that follow it. `{{` and `}}`
//! stand for the braces themselves.
//!
//! Between the braces may stand `:` and how to write the value: `{:8}` at least 8
//! characters wide, `{:<8}` and `{:>8}` with the value at the left or the right,
//! `{:08}` filled up with zeros, `{:.2}` with two digits after the point, `{:x}` as
//! a hexadecimal number. `{:?}` is the same as `{}`.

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
                "a placeholder is `{{}}`, with its value after the template; `{{{name}}}` names one"
            )),
            Raw::Hole(_, s) => spec(&s).map(Piece::Value).ok_or_else(|| {
                format!(
                    "unknown format `{{:{s}}}`; a placeholder is `{{}}`, `{{:8}}`, `{{:<8}}`, `{{:>8}}`, `{{:08}}`, `{{:.2}}` or `{{:x}}`"
                )
            }),
        })
        .collect()
}

/// The template that stands for `text` itself.
pub(crate) fn escape(text: &str) -> String {
    text.replace('{', "{{").replace('}', "}}")
}

#[cfg(test)]
mod tests {
    use super::*;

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
