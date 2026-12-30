//! The templates of `print`, `format`, `panic` and `assert`: a string literal in
//! which every `{}` stands for one of the values that follow it. `{{` and `}}`
//! stand for the braces themselves.
//!
//! Between the braces may stand `:` and how to write the value: `{:8}` at least 8
//! characters wide, `{:<8}` and `{:>8}` with the value at the left or the right,
//! `{:^8}` in the middle, `{:*<8}` filled up with `*`, `{:08}` with zeros, `{:.2}` with two
//! digits after the point, `{:+}` with its sign, `{:x}`, `{:X}`, `{:b}` and `{:o}` in the
//! digits of another base, `{:#x}` with `0x` before them. `{:?}` puts a text or a character
//! in quotes, as they stand inside of other values anyway. `{:#?}` spreads a value over lines,
//! one for each part. In `{:.2?}` and `{:4?}` the rest is for every number inside of the value.
//!
//! `{:>*}` and `{:.*}` take the width and the digits from a value before the one to write.
//! `{:>w$.d$}` is read as that, with `w` and `d` among the values.
//!
//! `{name}`, `{point.x}` and `{a + b}` are read as well, in any string literal: `"{a}, {b}"`
//! is `format("{}, {}", a, b)`. In the tree the values stand after the template, and the
//! canonical text has the short ones in it. A literal with `\\{` in it is just a text.

use crate::ast::{Category, Kind, Node, Span};
use crate::parser::parse_snippet;

/// How to write one value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spec {
    /// The least number of characters.
    pub width: u32,
    pub side: Side,
    /// What fills it up to the width, if that is no space.
    pub fill: Option<char>,
    /// Digits after the point.
    pub digits: Option<u32>,
    /// The base a number is written in, if that is not 10.
    pub base: Option<Base>,
    /// The base stands before the digits, as in `0xff`.
    pub prefix: bool,
    /// A number that is not negative has a `+` before it.
    pub plus: bool,
    /// Texts and characters stand in quotes.
    pub quoted: bool,
    /// Every part of a value stands on a line of its own.
    pub pretty: bool,
    /// Zeros between the sign and the digits fill a number up to the width, whatever else
    /// is said about its side. For what is no number the `0` says nothing.
    pub zeros: bool,
    /// The width, and the digits, come as values of their own before the value.
    pub given_width: bool,
    pub given_digits: bool,
    /// Which of the values it is for, where the template says so by a number: `{1}`.
    pub at: Option<u32>,
}

impl Spec {
    /// How many values belong to it.
    pub fn takes(&self) -> usize {
        1 + usize::from(self.given_width) + usize::from(self.given_digits)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Binary,
    Octal,
    Hex,
    /// With the digits `A` to `F`.
    HexUpper,
    /// `1.5e3`, which is for numbers with a point as well.
    Exponent,
    /// `1.5E3`.
    ExponentUpper,
}

impl Base {
    /// One digit before the point and the power of ten after it.
    pub fn is_exponent(self) -> bool {
        matches!(self, Base::Exponent | Base::ExponentUpper)
    }

    /// How many bits one digit stands for.
    pub fn bits(self) -> u32 {
        match self {
            Base::Binary => 1,
            Base::Octal => 3,
            Base::Hex | Base::HexUpper => 4,
            Base::Exponent | Base::ExponentUpper => 0,
        }
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Base::Binary => "0b",
            Base::Octal => "0o",
            Base::Hex | Base::HexUpper => "0x",
            Base::Exponent | Base::ExponentUpper => "",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// Numbers at the right, everything else at the left.
    #[default]
    Natural,
    Left,
    Right,
    Center,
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
                let (name, spec) = match format_start(&hole) {
                    Some(at) => (&hole[..at], &hole[at + 1..]),
                    None => (hole.as_str(), ""),
                };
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

/// Where the `:` is that ends the value of a placeholder: not one of `m::f`, and none
/// inside of brackets or quotes.
fn format_start(hole: &str) -> Option<usize> {
    let b = hole.as_bytes();
    let mut open = 0;
    let mut quote = None;
    let mut i = 0;
    while i < b.len() {
        match (quote, b[i]) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), b'\\') => i += 1,
            (Some(_), _) => {}
            (None, c @ (b'"' | b'\'')) => quote = Some(c),
            (None, b'(' | b'[') => open += 1,
            (None, b')' | b']') => open -= 1,
            (None, b':') if b.get(i + 1) == Some(&b':') => i += 1,
            (None, b':') if open == 0 => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

/// The expression between the braces of a placeholder: anything but a literal, which
/// would more likely be part of a text with braces.
fn value_in(hole: &str) -> Option<Node> {
    let value = parse_snippet(Category::Expr, hole).ok()?;
    let is_value = matches!(
        value.kind,
        Kind::Var | Kind::Call | Kind::Index | Kind::Field | Kind::Binary | Kind::Unary
    );
    (is_value && value.comments.is_empty()).then_some(value)
}

/// The variables that the values between the braces of a text begin with.
pub(crate) fn shown_names(template: &str) -> Vec<String> {
    let mut names = Vec::new();
    for part in split(template).unwrap_or_default() {
        let Raw::Hole(value, how) = part else {
            continue;
        };
        let widths = how.split('$').rev().skip(1);
        let widths = widths.filter_map(|w| w.rsplit(|c: char| !is_in_name(c)).next());
        for name in [value.as_str()].into_iter().chain(widths) {
            let name: String = name.chars().take_while(|c| is_in_name(*c)).collect();
            if name.starts_with(|c: char| !c.is_ascii_digit()) {
                names.push(name);
            }
        }
    }
    names
}

fn is_in_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Gives every node of a value taken out of a text the place of the text.
fn placed(mut value: Node, text: &Node) -> Node {
    value.span = text.span;
    value.kids = value.kids.into_iter().map(|k| placed(k, text)).collect();
    value
}

fn spec(s: &str) -> Option<Spec> {
    let mut spec = Spec::default();
    let mut s = s;
    if let Some(rest) = s.strip_suffix('?') {
        spec.quoted = true;
        s = rest;
    }
    let side = |c: char| {
        Some(match c {
            '<' => Side::Left,
            '>' => Side::Right,
            '^' => Side::Center,
            _ => return None,
        })
    };
    let mut start = s.chars();
    match (start.next(), start.next().and_then(side)) {
        (Some(fill), Some(found)) => {
            spec.side = found;
            spec.fill = Some(fill).filter(|c| *c != ' ');
            s = start.as_str();
        }
        (Some(first), None) => {
            if let Some(found) = side(first) {
                spec.side = found;
                s = &s[1..];
            }
        }
        _ => {}
    }
    if let Some(rest) = s.strip_prefix('+') {
        spec.plus = true;
        s = rest;
    }
    if let Some(rest) = s.strip_prefix('#') {
        spec.prefix = true;
        s = rest;
    }
    // `{:08}`, and `{:0w$}` with the width among the values.
    if s.starts_with('0') && s[1..].starts_with(|c: char| c.is_ascii_digit() || c == '*') {
        spec.zeros = true;
        s = &s[1..];
    }
    let bases = [
        ('b', Base::Binary),
        ('o', Base::Octal),
        ('x', Base::Hex),
        ('X', Base::HexUpper),
        ('e', Base::Exponent),
        ('E', Base::ExponentUpper),
    ];
    if let Some((_, base)) = bases.into_iter().find(|(c, _)| s.ends_with(*c)) {
        spec.base = Some(base);
        s = &s[..s.len() - 1];
    }
    if spec.quoted && spec.base.is_some_and(Base::is_exponent) {
        return None;
    }
    if spec.prefix && spec.base.is_none() {
        // `{:#}` is for a type of the program that asks for it. Any other value is as with `{}`.
        (spec.prefix, spec.pretty) = (false, true);
    }
    let (width, digits) = match s.split_once('.') {
        Some((w, d)) => (w, Some(d)),
        None => (s, None),
    };
    if width == "*" {
        spec.given_width = true;
    } else if !width.is_empty() {
        spec.width = width.parse().ok().filter(|w| *w <= MAX_WIDTH)?;
    }
    if digits == Some("*") {
        spec.given_digits = true;
    } else if let Some(d) = digits {
        spec.digits = Some(d.parse().ok().filter(|d| *d <= MAX_DIGITS)?);
    }
    Some(spec)
}

/// Whether a placeholder says by a number which value it is for, and needs no other one.
fn is_numbered(name: &str, how: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit()) && !how.contains(['$', '*'])
}

/// Whether every placeholder of a template has a number, or none.
pub(crate) fn is_even(pieces: &[Piece]) -> bool {
    let mut values = pieces.iter().filter_map(|p| match p {
        Piece::Value(spec) => Some(spec.at.is_some()),
        Piece::Text(_) => None,
    });
    let first = values.next();
    values.all(|at| Some(at) == first)
}

/// The template with a number in every placeholder. `None` when one holds a value itself or takes
/// several.
pub(crate) fn numbered(template: &str) -> Option<String> {
    let mut text = String::new();
    let mut next = 0;
    for raw in split(template).ok()? {
        let (name, how) = match raw {
            Raw::Text(t) => {
                text.push_str(&escape(&t));
                continue;
            }
            Raw::Hole(name, how) => (name, how),
        };
        let at = match name.is_empty() {
            true => {
                next += 1;
                next - 1
            }
            false => name.parse().ok()?,
        };
        if !is_numbered(&at.to_string(), &how) {
            return None;
        }
        let colon = if how.is_empty() { "" } else { ":" };
        text.push_str(&format!("{{{at}{colon}{how}}}"));
    }
    Some(text)
}

/// The values a template asks for by their numbers, in the order it needs them, and whether each
/// is written with `?`. A width stands before the value it is for.
pub(crate) fn uses(template: &str) -> Vec<(usize, bool)> {
    let mut found = Vec::new();
    let mut next = 0;
    for raw in split(template).unwrap_or_default() {
        let Raw::Hole(name, how) = raw else {
            continue;
        };
        let (how, names) = without_names(&how);
        let Some(spec) = spec(&how) else {
            continue;
        };
        found.extend(names.iter().filter_map(|n| Some((n.parse().ok()?, false))));
        let own = match name.is_empty() {
            true => spec.takes().saturating_sub(names.len()),
            false => 0,
        };
        found.extend((next..next + own).map(|i| (i, spec.quoted)));
        next += own;
        found.extend(name.parse().ok().map(|at| (at, spec.quoted)));
    }
    found
}

/// Functions that nobody sees a trace of, on a value and by themselves.
const LOOKS: [&str; 16] = [
    "len",
    "to_string",
    "clone",
    "format",
    "is_empty",
    "is_some",
    "is_none",
    "iter",
    "as_str",
    "as_ref",
    "to_uppercase",
    "to_lowercase",
    "trim",
    "abs",
    "sqrt",
    "to_f64",
];

/// Whether working the value out can do something that others see, as far as its form says.
pub(crate) fn acts(value: &Node) -> bool {
    let does = match value.kind {
        Kind::Call => {
            let name = value.val.strip_prefix('.').unwrap_or(&value.val);
            // `Some(x)` only puts a value into another.
            let is_made =
                name.starts_with(|c: char| c.is_ascii_uppercase()) && !name.contains("::");
            !is_made && !LOOKS.contains(&name)
        }
        Kind::Assign | Kind::AssignIndex | Kind::AssignTuple | Kind::Return | Kind::Try => true,
        _ => false,
    };
    does || value.kids.iter().any(acts)
}

/// Whether it does not matter when, and how often, the value is looked at: a literal, or a place
/// that Rust lets nobody change before the text is written.
pub(crate) fn is_still(value: &Node) -> bool {
    match value.kind {
        Kind::Var | Kind::Int | Kind::Float | Kind::Str | Kind::Bool | Kind::Char => true,
        Kind::Field | Kind::Index | Kind::Ref | Kind::Range => value.kids.iter().all(is_still),
        Kind::Unary => value.val == "*" && value.kids.iter().all(is_still),
        _ => false,
    }
}

/// The last of these values that has to be worked out before the text is put together, because
/// the text needs it before one that stands in front of it, or more than once.
pub(crate) fn last_moved(values: &[Node], uses: &[(usize, bool)]) -> Option<usize> {
    let place = |i: usize| uses.iter().position(|(at, _)| *at == i);
    let is_moved = |i: usize| {
        if is_still(&values[i]) {
            return false;
        }
        let Some(own) = place(i) else {
            return false;
        };
        let is_later = |j: usize| place(j).is_some_and(|p| p > own);
        let is_seen = |j: usize| !is_still(&values[j]) && (acts(&values[i]) || acts(&values[j]));
        uses[own + 1..].iter().any(|(at, _)| *at == i) || (0..i).any(|j| is_later(j) && is_seen(j))
    };
    (0..values.len()).rev().find(|i| is_moved(*i))
}
pub fn parse(template: &str) -> Result<Vec<Piece>, String> {
    split(template)?
        .into_iter()
        .map(|raw| match raw {
            Raw::Text(t) => Ok(Piece::Text(t)),
            Raw::Hole(name, how) if is_numbered(&name, &how) => {
                let at = name.parse().ok();
                let spec = spec(&how).map(|s| Piece::Value(Spec { at, ..s }));
                spec.ok_or_else(|| format!("unknown format `{{{name}:{how}}}`"))
            }
            Raw::Hole(name, _) if !name.is_empty() => Err(format!(
                "a placeholder is `{{}}`, with its value after the template, or it holds the value itself; `{{{name}}}` is neither, and braces that are part of the text are doubled"
            )),
            Raw::Hole(_, s) => spec(&s).map(Piece::Value).ok_or_else(|| {
                format!(
                    "unknown format `{{:{s}}}`; a placeholder is `{{}}`, `{{:8}}`, `{{:<8}}`, `{{:>8}}`, `{{:^8}}`, `{{:08}}`, `{{:.2}}`, `{{:x}}` or `{{:b}}`"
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

/// Longest value that is written inside of a template.
const MAX_INSIDE: usize = 40;

/// The opposite of `take_names_out`: which argument is the template, its text with the
/// short ones of the values in their places, and which arguments those are. `None` when
/// there are none.
pub(crate) fn put_values_in(
    function: &str,
    args: &[Node],
    print: impl Fn(&Node) -> String,
) -> Option<(usize, String, Vec<usize>)> {
    let at = template_of(function)?;
    let template = args.get(at).filter(|t| t.kind == Kind::Str)?;
    if args.len() == at + 1 {
        return None;
    }
    let mut taken = Vec::new();
    let mut next = at + 1;
    let mut text = String::new();
    // The template as it is read back.
    let mut plain = String::new();
    for r in split(&template.val).ok()? {
        let spec = match r {
            Raw::Text(t) => {
                text.push_str(&escape(&t));
                plain.push_str(&escape(&t));
                continue;
            }
            Raw::Hole(name, spec) if name.is_empty() && !spec.contains('*') => spec,
            Raw::Hole(..) => return None,
        };
        let value = args.get(next).map(&print).unwrap_or_default();
        let is_short =
            value.len() <= MAX_INSIDE && !value.contains(['"', '\'', '{', '}', '\\', '\n']);
        text.push('{');
        // What is read from there has to be the same again.
        if is_short && value_in(&value).is_some_and(|v| v.same_tree(&args[next])) {
            taken.push(next);
            text.push_str(&value);
        }
        let end = match spec.as_str() {
            "" => "}".to_string(),
            spec => format!(":{spec}}}"),
        };
        text.push_str(&end);
        plain.push('{');
        plain.push_str(&end);
        next += 1;
    }
    let fits = next == args.len() && plain == template.val && !taken.is_empty();
    fits.then_some((at, text, taken))
}

/// The operands of `a + b + c`.
fn operands(n: &Node) -> Vec<&Node> {
    if n.kind != Kind::Binary || n.val != "+" {
        return vec![n];
    }
    let mut all = operands(&n.kids[0]);
    all.push(&n.kids[1]);
    all
}

/// What a string literal with values between braces stands for, as `"{a} of {b}"`: a
/// `format` of them. `None` for a text that is just a text.
pub(crate) fn filled(text: &Node) -> Option<Node> {
    if !text.val.contains('{') {
        return None;
    }
    let mut template = String::new();
    let mut values = Vec::new();
    for r in split(&text.val).ok()? {
        match r {
            Raw::Text(t) => template.push_str(&escape(&t)),
            Raw::Hole(value, how) => {
                let (how, names) = without_names(&how);
                spec(&how)?;
                for name in names {
                    values.push(placed(value_in(&name)?, text));
                }
                values.push(placed(value_in(&value)?, text));
                template.push_str(&hole(&how));
            }
        }
    }
    if values.is_empty() {
        return None;
    }
    let mut kids = vec![Node::new(Kind::Str, template, vec![]).at(text.span)];
    kids.extend(values);
    Some(Node::new(Kind::Call, "format", kids).at(text.span))
}

/// A template without values as the text it stands for: `"{{"` is a brace.
pub(crate) fn plain(text: Node) -> Node {
    if text.kind != Kind::Str || !text.val.contains(['{', '}']) {
        return text;
    }
    let texts = split(&text.val).ok().and_then(|raw| {
        let part = |r: Raw| match r {
            Raw::Text(t) => Some(t),
            Raw::Hole(..) => None,
        };
        raw.into_iter().map(part).collect::<Option<String>>()
    });
    match texts {
        Some(val) => Node { val, ..text },
        None => text,
    }
}

/// The format with `*` for a width or digits that a variable or an argument says, as in
/// `>w$.d$`, and what these are.
fn without_names(spec: &str) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut names = Vec::new();
    let mut word = String::new();
    for c in spec.chars() {
        match c {
            '$' => {
                let (zero, name) = after_zero(&word);
                out.push_str(zero);
                names.push(name.to_string());
                word.clear();
                out.push('*');
            }
            c if c.is_ascii_alphanumeric() || c == '_' => word.push(c),
            c => {
                out.push_str(&std::mem::take(&mut word));
                out.push(c);
            }
        }
    }
    out.push_str(&word);
    // `>08` and the like have no names.
    match names.is_empty() {
        true => (spec.to_string(), names),
        false => (out, names),
    }
}

/// The zero that asks for zeros, and the name after it: `0w$` is a width `w`, as `08` is 8.
fn after_zero(word: &str) -> (&str, &str) {
    match word.len() > 1 && word.starts_with('0') {
        true => word.split_at(1),
        false => ("", word),
    }
}

/// A placeholder with the given format.
fn hole(spec: &str) -> String {
    match spec {
        "" => "{}".to_string(),
        spec => format!("{{:{spec}}}"),
    }
}

/// The template and the values of a `format`, for one that has a template.
fn formatted(n: &Node) -> Option<(&Node, &[Node])> {
    let (template, values) = n.kids.split_first()?;
    let fits = n.kind == Kind::Call && n.val == "format" && template.kind == Kind::Str;
    fits.then_some((template, values))
}

/// A template made of several texts and values.
#[derive(Default)]
struct Joined {
    text: String,
    values: Vec<Node>,
}

impl Joined {
    fn add(&mut self, part: &Node) {
        if let Some((template, values)) = formatted(part) {
            self.text.push_str(&template.val);
            self.values.extend_from_slice(values);
        } else if part.kind == Kind::Str {
            self.text.push_str(&escape(&part.val));
        } else {
            self.text.push_str("{}");
            self.values.push(part.clone());
        }
    }

    fn into_args(self, span: Span) -> impl Iterator<Item = Node> {
        let template = Node::new(Kind::Str, self.text, vec![]).at(span);
        std::iter::once(template).chain(self.values)
    }
}

/// `print("{n} = " + rest)` is short for `print("{n} = {rest}")`.
fn put_together(args: &mut Vec<Node>, at: usize) {
    let parts = operands(&args[at]);
    if !parts.iter().any(|p| formatted(p).is_some()) {
        return;
    }
    let mut joined = Joined::default();
    parts.into_iter().for_each(|p| joined.add(p));
    let span = args[at].span;
    args.splice(at..=at, joined.into_args(span));
}

/// `print("sum", a, b)` writes its values with a space between them. It is short for
/// `print("sum {} {}", a, b)`.
fn spread(args: &mut Vec<Node>) {
    let has_holes = |text: &str| {
        let raw = split(text).unwrap_or_default();
        raw.iter().any(|r| matches!(r, Raw::Hole(..)))
    };
    let first = &args[0];
    if args.len() < 2 || first.kind == Kind::Str && has_holes(&first.val) {
        return;
    }
    let span = first.span;
    let mut joined = Joined::default();
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            joined.text.push(' ');
        }
        match a.kind {
            // The first text is a template by itself, braces and all.
            Kind::Str if i == 0 && split(&a.val).is_ok() => joined.text.push_str(&a.val),
            _ => joined.add(a),
        }
    }
    args.splice(.., joined.into_args(span));
}

/// The values of a `print` that has nothing but spaces between them, which is written
/// `print(a, b)`. Texts among them would be read as part of the template.
pub(crate) fn spread_out<'n>(function: &str, args: &'n [Node]) -> Option<&'n [Node]> {
    let (template, values) = args.split_first()?;
    let fits = matches!(function, "print" | "eprint")
        && template.kind == Kind::Str
        && values.len() > 1
        && template.val.len() == 3 * values.len() - 1
        && template.val.split(' ').all(|part| part == "{}")
        && values.iter().all(|v| v.kind != Kind::Str);
    fits.then_some(values)
}

/// `"{name}"` is short for `"{}"` with `name` among the values: puts it there. So is
/// `"{a + b}"`.
pub(crate) fn take_names_out(function: &str, args: &mut Vec<Node>) {
    let Some(at) = template_of(function).filter(|at| *at < args.len()) else {
        return;
    };
    if matches!(function, "print" | "eprint") {
        spread(args);
    }
    put_together(args, at);
    let template = &args[at];
    if template.kind != Kind::Str || !template.val.contains('{') {
        return;
    }
    let raw = split(&template.val).unwrap_or_default();
    let has_value =
        |r: &Raw| matches!(r, Raw::Hole(value, how) if !value.is_empty() || how.contains('$'));
    if !raw.iter().any(has_value) {
        return;
    }
    let args_after = &args[at + 1..];
    // Values that act are worked out in the order they are written in, so they stay in it.
    let is_moved = last_moved(args_after, &uses(&template.val)).is_some();
    if is_moved && numbered(&template.val).is_some() {
        return;
    } // `{0}` is the first value.
    let mut by_number = vec![0; args_after.len()];
    let mut named = |name: &str| -> Option<Node> {
        let Ok(number) = name.parse::<usize>() else {
            return value_in(name).map(|v| placed(v, template));
        };
        let value = args_after.get(number)?;
        by_number[number] += 1;
        // Working it out twice could do something twice.
        let is_plain = matches!(
            value.kind,
            Kind::Var | Kind::Field | Kind::Int | Kind::Float | Kind::Str | Kind::Bool | Kind::Char
        );
        (by_number[number] == 1 || is_plain).then(|| value.clone())
    };
    let mut text = String::new();
    let mut values = Vec::new();
    let mut next = 0;
    for r in &raw {
        let (name, how) = match r {
            Raw::Text(t) => {
                text.push_str(&escape(t));
                continue;
            }
            Raw::Hole(name, spec) => (name, spec),
        };
        let (how, names) = without_names(how);
        let Some(spec) = self::spec(&how) else {
            return;
        };
        for name in &names {
            match named(name) {
                Some(value) => values.push(value),
                None => return,
            }
        }
        if name.is_empty() {
            let count = spec.takes() - names.len();
            let Some(own) = args_after.get(next..next + count) else {
                return;
            };
            values.extend_from_slice(own);
            next += count;
        } else {
            match named(name) {
                Some(value) => values.push(value),
                None => return,
            }
        }
        text.push_str(&hole(&how));
    }
    let left = (next..args_after.len()).filter(|i| by_number[*i] == 0);
    values.extend(left.map(|i| args_after[i].clone()));
    args.truncate(at + 1);
    args[at].val = text;
    args.extend(values);
}

/// The template and the values in it when `text`, which is none, seems to be meant as
/// one: it holds `{name}` or `{a + b}` with variables that are known. Braces that hold
/// anything else are doubled. A text that is nothing but `{name}` is one to search for.
pub(crate) fn meant(text: &str, is_known: impl Fn(&str) -> bool) -> Option<(String, Vec<Node>)> {
    fn all_known(n: &Node, is_known: &dyn Fn(&str) -> bool) -> bool {
        (n.kind != Kind::Var || is_known(&n.val)) && n.kids.iter().all(|k| all_known(k, is_known))
    }
    fn names_one(n: &Node) -> bool {
        n.kind == Kind::Var || n.kids.iter().any(names_one)
    }
    let mut template = String::new();
    let mut values = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let (before, from) = rest.split_at(open);
        template.push_str(&escape(before));
        let hole = from[1..].split_once('}').map(|(hole, _)| hole);
        let value = hole.and_then(value_in);
        let value = value.filter(|v| names_one(v) && all_known(v, &is_known));
        match (hole, value) {
            (Some(hole), Some(value)) => {
                template.push_str("{}");
                values.push(value);
                rest = &from[hole.len() + 2..];
            }
            _ => {
                template.push_str("{{");
                rest = &from[1..];
            }
        }
    }
    template.push_str(&escape(rest));
    (!values.is_empty() && template != "{}").then_some((template, values))
}

/// The template with the numbers of the values that have a name instead of these names.
pub(crate) fn with_numbers(template: &str, number: impl Fn(&str) -> Option<usize>) -> String {
    let Ok(raw) = split(template) else {
        return template.to_string();
    };
    let own = |name: &str| number(name).map_or(name.to_string(), |at| at.to_string());
    let mut out = String::new();
    for r in raw {
        match r {
            Raw::Text(t) => out.push_str(&escape(&t)),
            Raw::Hole(name, how) => {
                let mut parts = how.split('$').peekable();
                let mut spec = String::new();
                while let Some(part) = parts.next() {
                    if parts.peek().is_none() {
                        spec.push_str(part);
                        break;
                    }
                    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
                    let start = part.rfind(|c| !is_word(c)).map_or(0, |at| {
                        at + part[at..].chars().next().map_or(1, char::len_utf8)
                    });
                    let (zero, word) = after_zero(&part[start..]);
                    spec.push_str(&format!("{}{zero}{}$", &part[..start], own(word)));
                }
                out.push_str(&match spec.as_str() {
                    "" => format!("{{{}}}", own(&name)),
                    spec => format!("{{{}:{spec}}}", own(&name)),
                });
            }
        }
    }
    out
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
        let shown = |values: Vec<Node>| {
            let texts = values.iter().map(crate::printer::print_snippet);
            texts.collect::<Vec<_>>().join(" ")
        };
        let found = |t: &str| meant(t, known).map(|(t, values)| (t, shown(values)));
        let is = |t: &str, names: &str| Some((t.to_string(), names.to_string()));
        assert_eq!(
            found("no `{word}` at {p.x}"),
            is("no `{}` at {}", "word p.x")
        );
        assert_eq!(found("{\"id\": {word}}"), is("{{\"id\": {}}}", "word"));
        assert_eq!(found("{word}"), None);
        assert_eq!(found("{word + 1}, "), is("{}, ", "word + 1"));
        assert_eq!(
            found("a {len(word)} {1} {f()}"),
            is("a {} {{1}} {{f()}}", "len(word)")
        );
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
        assert_eq!(
            split("{m::f(a[\":\"]):>5}"),
            Ok(vec![Raw::Hole(
                "m::f(a[\":\"])".to_string(),
                ">5".to_string()
            )])
        );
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
        assert!(one("{:?}").quoted && one("{:>5?}").quoted);
        assert!(one("{:#?}").pretty && !one("{:#?}").prefix && !one("{:#x}").pretty);
        // For the types of the program that ask for it.
        assert!(one("{:#}").pretty && !one("{:#}").quoted);
        assert_eq!((one("{1:>4}").at, one("{}").at), (Some(1), None));
        assert!(parse("{name}").is_err() && parse("{0:*}").is_err());
        assert!(one("{:>*}").given_width && one("{:.*}").given_digits);
        assert_eq!(one("{:*.*}").takes(), 3);
        assert_eq!((one("{:8}").width, one("{:8}").side), (8, Side::Natural));
        assert_eq!((one("{:<5}").width, one("{:<5}").side), (5, Side::Left));
        assert_eq!((one("{:>5}").width, one("{:>5}").side), (5, Side::Right));
        assert_eq!((one("{:08}").width, one("{:08}").zeros), (8, true));
        assert!(one("{:*<08}").zeros && one("{:*<08}").side == Side::Left);
        assert!(one("{:0*}").zeros && one("{:0*}").given_width && !one("{:8}").zeros);
        assert_eq!(
            without_names(">0w$.p$"),
            (">0*.*".to_string(), vec!["w".to_string(), "p".to_string()])
        );
        assert_eq!(
            without_names("0$"),
            ("*".to_string(), vec!["0".to_string()])
        );
        assert_eq!((one("{:8.3}").width, one("{:8.3}").digits), (8, Some(3)));
        assert!(one("{:x}").base == Some(Base::Hex) && one("{:02x}").width == 2);
        assert_eq!(one("{:>12.3e}").digits, Some(3));
        assert_eq!(one("{:E}").base, Some(Base::ExponentUpper));
        let framed = one("{:*^+#12b}");
        assert_eq!((framed.fill, framed.side), (Some('*'), Side::Center));
        assert!(framed.plus && framed.prefix && framed.base == Some(Base::Binary));
        assert_eq!((one("{:<<3}").fill, one("{:<3}").fill), (Some('<'), None));
        assert_eq!(one("{:0}").width, 0);
    }
}
