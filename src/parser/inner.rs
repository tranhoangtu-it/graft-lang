//! Declarations inside of a function, which others cannot see: two functions can each have a
//! `fn go` of their own. Here all declarations of a file are beside each other, so one whose
//! name is there twice gets the name of the function around it in front.

use crate::lexer::{Token, T};

use super::scopes::end_of_header;

/// What a brace belongs to.
enum Around {
    Function(String),
    /// An `impl` or a `trait`, whose functions belong to a type.
    Type,
    Other,
}

struct Declared {
    name: String,
    /// The innermost block it is in, and the function; none for one of the file.
    inside: Option<(usize, usize, String)>,
    is_type: bool,
}

fn word(t: Option<&Token>) -> Option<&str> {
    match t.map(|t| &t.t) {
        Some(T::Ident(w)) => Some(w),
        _ => None,
    }
}

/// All declarations with a name, but not the functions of types.
fn declared(toks: &[Token]) -> Vec<Declared> {
    let mut all: Vec<Declared> = Vec::new();
    let mut open: Vec<(usize, Around)> = Vec::new();
    let mut next = Around::Other;
    // Where the parameters end of the function that was read last. They can have braces of
    // their own.
    let mut header = 0;
    for (i, t) in toks.iter().enumerate() {
        if i < header {
            continue;
        }
        match &t.t {
            T::LBrace => open.push((i, std::mem::replace(&mut next, Around::Other))),
            T::RBrace => {
                let Some((from, _)) = open.pop() else {
                    return Vec::new();
                };
                for d in all.iter_mut().filter_map(|d| d.inside.as_mut()) {
                    if d.0 == from {
                        d.1 = i;
                    }
                }
            }
            T::Semi => next = Around::Other,
            T::Ident(w) if w == "impl" || w == "trait" => next = Around::Type,
            T::Fn | T::Struct | T::Enum | T::Const => {
                let Some(name) = word(toks.get(i + 1)) else {
                    continue;
                };
                if t.t == T::Fn {
                    next = Around::Function(name.to_string());
                    header = end_of_header(toks, i);
                }
                let of = open.iter().rev().find_map(|(_, around)| match around {
                    Around::Function(name) => Some(name.clone()),
                    _ => None,
                });
                let inside = match (open.last(), of) {
                    (None, _) => None,
                    (Some((_, Around::Type)), _) | (_, None) => continue,
                    (Some((from, _)), Some(of)) => Some((*from, toks.len(), of)),
                };
                all.push(Declared {
                    name: name.to_string(),
                    inside,
                    is_type: matches!(t.t, T::Struct | T::Enum),
                });
            }
            _ => {}
        }
    }
    all
}

/// The name with that of the function in front: `solve_go`, or `SolveState` for a type.
fn full_name(d: &Declared, of: &str) -> String {
    let of = &super::marks::plain(of);
    if !d.is_type {
        return format!("{of}_{}", d.name);
    }
    let parts = of.split('_').filter(|p| !p.is_empty()).map(|p| {
        let (first, rest) = p.split_at(p.chars().next().map_or(0, char::len_utf8));
        format!("{}{rest}", first.to_uppercase())
    });
    parts.collect::<String>() + &d.name
}

/// Whether the name at `at` is that of a field: `.go`, or `go: value` in a struct.
fn is_field(toks: &[Token], at: usize) -> bool {
    let before = at.checked_sub(1).map(|i| &toks[i].t);
    let after = toks.get(at + 1).map(|t| &t.t);
    before == Some(&T::Dot)
        || matches!(before, Some(T::LBrace | T::Comma)) && after == Some(&T::Colon)
}

pub(super) fn tell_apart(toks: &mut [Token]) {
    let all = declared(toks);
    for (i, d) in all.iter().enumerate() {
        let Some((from, to, of)) = &d.inside else {
            continue;
        };
        let is_other = |(k, o): (usize, &Declared)| k != i && o.name == d.name;
        if !all.iter().enumerate().any(is_other) {
            continue;
        }
        let mut full = full_name(d, of);
        while toks
            .iter()
            .any(|t| matches!(&t.t, T::Ident(w) if *w == full))
        {
            full.push('_');
        }
        // The value of a constant can be asked for in a text.
        let in_text = format!("{{{}", d.name);
        let is_in_text =
            |t: &Token| matches!(&t.t, T::Str(s) if s.contains(&in_text)) && !d.is_type;
        if toks[*from..*to].iter().any(is_in_text) {
            continue;
        }
        for at in *from..*to {
            if is_field(toks, at) {
                continue;
            }
            if let T::Ident(w) = &mut toks[at].t {
                let rest = w.strip_prefix(d.name.as_str());
                let rest = rest.filter(|r| r.is_empty() || r.starts_with("::"));
                if let Some(rest) = rest {
                    *w = format!("{full}{rest}");
                }
            }
        }
    }
}
