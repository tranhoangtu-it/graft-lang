//! What stands around functions in Rust: `impl Trait for Type`, bounds, declarations inside
//! of functions. A trait says that types have certain functions; here a type just has them,
//! so what is written for a trait belongs to the type, and the rest says nothing.

use std::collections::HashMap;
use std::mem;

use crate::ast::{is_value, Kind, Node, Span};
use crate::lexer::{Token, T};
use crate::traits::{ANY, DEBUG, DISPLAY, NUMERIC, SELF};
use crate::types::{Ty, ERROR, STR_REF};

use super::scopes::end_of_header;
use super::self_calls::{asked_in, name_traits, typed_self, Asked};
use super::{handles, operators, Parser, R};

/// The functions a trait has a body for and the constants it has a value for, each with its
/// tokens, and the names of its type parameters.
#[derive(Clone, Default)]
pub(super) struct Given {
    generics: Vec<String>,
    functions: Vec<(String, Vec<Token>)>,
    /// All that it asks for.
    pub(super) asks: Vec<Asked>,
    /// Its constants, with or without a value.
    consts: Vec<String>,
}

impl Given {
    /// The functions and constants that a type with the trait has.
    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        let asked = self.asks.iter().map(|a| a.name.as_str());
        asked.chain(self.consts.iter().map(String::as_str))
    }
}

/// What stands after the `:` of a type parameter, or after `impl` or `dyn`.
#[derive(Default)]
pub(super) struct Bounds {
    /// The type it says something is, as `Fn(A) -> B` does.
    pub(super) ty: Option<Ty>,
    /// The traits of the program, and those by which a value is written out.
    pub(super) traits: Vec<Node>,
    /// One that says nothing, since every type has it.
    of_every: Option<String>,
    /// Whether `Any` is among them.
    is_any: bool,
    /// It is what a value is turned into, `Into<i64>`, and not what the value is.
    pub(super) converts: bool,
    /// Whether it is an iterator, whose values are taken one after the other.
    pub(super) is_iterator: bool,
    /// The type of what it can be looked for by, `Q` of `K: Borrow<Q>`.
    pub(super) seen_as: Option<Ty>,
}

impl Bounds {
    /// The traits that a type has only if the program says so.
    pub(super) fn own(self) -> Vec<Node> {
        let mut own = self.traits;
        // `Add + Mul` is one thing to have.
        let mut is_numeric = false;
        own.retain(|t| match t.ty.get() {
            Some(NUMERIC) => !std::mem::replace(&mut is_numeric, true),
            of => !matches!(of, Some(DISPLAY | DEBUG)),
        });
        own
    }
}

/// The modules of Rust that traits are in.
const OF_RUST: [&str; 19] = [
    "std", "core", "alloc", "any", "borrow", "clone", "cmp", "convert", "default", "error", "fmt",
    "hash", "io", "iter", "marker", "ops", "panic", "str", "string",
];

/// Traits of Rust that every type has here, or that say nothing. One that is not among them
/// is a trait of the program.
const EVERY_TYPE: [&str; 46] = [
    // How a value is written is asked where it is, by `{:x}`.
    "Binary",
    "Octal",
    "LowerHex",
    "UpperHex",
    "LowerExp",
    "UpperExp",
    "Clone",
    "Copy",
    "PartialEq",
    "Eq",
    "PartialOrd",
    "Ord",
    "Hash",
    "Default",
    "Send",
    "Sync",
    "Sized",
    "Unpin",
    "UnwindSafe",
    "RefUnwindSafe",
    "Any",
    "Into",
    "From",
    "TryFrom",
    "TryInto",
    "AsRef",
    "AsMut",
    "Borrow",
    "BorrowMut",
    "ToOwned",
    "FromStr",
    "Not",
    "BitAnd",
    "BitOr",
    "BitXor",
    "Shl",
    "Shr",
    "Index",
    "IndexMut",
    "Deref",
    "DerefMut",
    "Drop",
    "Extend",
    "FromIterator",
    "Iterator",
    "IntoIterator",
];

/// Traits by which a type parameter stands for something to calculate with.
const CALCULATES: [&str; 13] = [
    "Add",
    "Sub",
    "Mul",
    "Div",
    "Rem",
    "Neg",
    "AddAssign",
    "SubAssign",
    "MulAssign",
    "DivAssign",
    "RemAssign",
    "Sum",
    "Product",
];

/// Traits whose functions the operators and `print` look for, or that say nothing here.
/// What others of the library do cannot be said for a type.
const UNKNOWN: [&str; 1] = ["BuildHasher"];

/// Functions for a text that take that of the input when they are given none.
pub(super) const OF_INPUT: [&str; 5] = ["lines", "words", "ints", "floats", "chars"];

/// Where the brace closes that opens at `from`.
pub(super) fn closing(toks: &[Token], from: usize) -> usize {
    let mut open = 0;
    for (i, t) in toks.iter().enumerate().skip(from) {
        match t.t {
            T::LBrace => open += 1,
            T::RBrace => open -= 1,
            _ => {}
        }
        if open == 0 {
            return i;
        }
    }
    toks.len().saturating_sub(1)
}

/// Every `trait` of the file with the functions it has bodies for.
fn read_traits(toks: &[Token]) -> HashMap<String, Given> {
    let mut traits = HashMap::new();
    for i in 0..toks.len().saturating_sub(1) {
        let (T::Ident(word), T::Ident(name)) = (&toks[i].t, &toks[i + 1].t) else {
            continue;
        };
        if word != "trait" {
            continue;
        }
        let Some(open) = (i..toks.len()).find(|k| toks[*k].t == T::LBrace) else {
            continue;
        };
        // `<A, B: C>` after the name.
        let header = &toks[i + 2..open];
        let is_open = header.first().is_some_and(|t| t.t == T::Lt);
        let list = header.iter().take_while(|t| is_open && t.t != T::Gt);
        let starts = |pair: &[&Token]| matches!(pair[0].t, T::Lt | T::Comma);
        let generics = list.collect::<Vec<_>>();
        let generics = generics.windows(2).filter(|p| starts(p));
        let inside = &toks[open + 1..closing(toks, open)];
        let given = Given {
            generics: generics
                .filter_map(|p| match &p[1].t {
                    T::Ident(name) => Some(name.clone()),
                    _ => None,
                })
                .collect(),
            functions: given_in(inside),
            asks: asked_in(inside),
            consts: super::several::declared_in(toks, open)
                .filter(|(kind, _)| **kind == T::Const)
                .map(|(_, name)| name.to_string())
                .collect(),
        };
        traits.insert(name.clone(), given);
    }
    traits
}

/// What stands between the braces that open at `open`, cut at the commas that are inside of
/// nothing else: the fields of a struct or the variants of an enum. Of each the first name.
fn members_in(toks: &[Token], open: usize) -> Vec<String> {
    let mut names = Vec::new();
    let mut depth = 0;
    let mut is_start = true;
    for t in &toks[open + 1..closing(toks, open)] {
        match &t.t {
            T::LBrace | T::LParen | T::LBracket | T::Lt => depth += 1,
            T::RBrace | T::RParen | T::RBracket | T::Gt => depth -= 1,
            T::Shr => depth -= 2,
            T::Comma if depth == 0 => is_start = true,
            T::Ident(w) if depth == 0 && is_start && w != "pub" => {
                names.push(w.clone());
                is_start = false;
            }
            _ => {}
        }
    }
    names
}

/// The members of every type of the file that is declared with `word`.
fn declared(toks: &[Token], word: &T) -> HashMap<String, Vec<String>> {
    let mut found = HashMap::new();
    for i in 0..toks.len().saturating_sub(1) {
        let T::Ident(name) = &toks[i + 1].t else {
            continue;
        };
        let ends = |t: &&Token| matches!(t.t, T::LBrace | T::Semi | T::LParen);
        if toks[i].t == *word
            && toks[i..]
                .iter()
                .find(ends)
                .is_some_and(|t| t.t == T::LBrace)
        {
            let open = i + toks[i..].iter().take_while(|t| t.t != T::LBrace).count();
            found.insert(name.clone(), members_in(toks, open));
        }
    }
    found
}

/// By which traits `#[derive(..)]` lets values of the type `name` be compared, which is declared
/// after the tokens `before`.
fn compared<'t>(before: &'t [Token], name: &'t str) -> impl Iterator<Item = (String, String)> + 't {
    let head = before.iter().rev();
    let head = head.take_while(|t| !matches!(t.t, T::RBrace | T::Semi));
    head.filter_map(move |t| match &t.t {
        T::Ident(w) if matches!(w.as_str(), "PartialEq" | "PartialOrd" | "Ord") => {
            Some((name.to_string(), w.clone()))
        }
        _ => None,
    })
}

/// Whether the function that comes next is the one of an `impl Clone for Name`: how often a value
/// is copied can show then, as it does when a value goes away.
fn in_clone(before: &[Token]) -> bool {
    let head = before.iter().rev().take(16);
    let mut head = head.skip_while(|t| t.t != T::For).skip(1);
    matches!(head.next().map(|t| &t.t), Some(T::Ident(w)) if w.rsplit("::").next() == Some("Clone"))
}

/// Whether the `clone` that comes next is called on what something leads to: `(*shared).clone()`,
/// `shared.as_ref().clone()`.
fn is_of_what_is_behind(before: &[Token]) -> bool {
    let [.., close, dot] = before else {
        return false;
    };
    let has_star = |t: &Token| t.t == T::Star;
    let is_ref = |t: &Token| matches!(&t.t, T::Ident(w) if w.ends_with("as_ref"));
    let near = &before[before.len().saturating_sub(9)..];
    dot.t == T::Dot && close.t == T::RParen && near.iter().any(|t| has_star(t) || is_ref(t))
}

/// The type that the `impl .. for Name {` before the tokens is for.
fn type_before(before: &[Token]) -> Option<String> {
    let at = before.iter().rposition(|t| t.t == T::For)?;
    match before.get(at + 1).map(|t| &t.t) {
        Some(T::Ident(name)) => Some(name.clone()),
        _ => None,
    }
}

/// Whether the type that goes on after a `[` says how many elements it has.
pub(super) fn has_length(rest: &[Token]) -> bool {
    let mut depth = 0;
    for tok in rest {
        match tok.t {
            T::LBracket => depth += 1,
            T::RBracket if depth == 0 => return false,
            T::RBracket => depth -= 1,
            T::Semi if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

/// The fields of the structs of the file.
fn read_fields(toks: &[Token]) -> HashMap<String, Vec<String>> {
    declared(toks, &T::Struct)
}

/// The variants that `use Name::*;` and `use Name::{A, B};` let stand without `Name::`,
/// each with its whole name.
fn read_opened(toks: &[Token]) -> HashMap<String, String> {
    let enums = declared(toks, &T::Enum);
    let mut opened = HashMap::new();
    for i in 0..toks.len().saturating_sub(4) {
        let (T::Ident(word), T::Ident(path)) = (&toks[i].t, &toks[i + 1].t) else {
            continue;
        };
        let last = path.rsplit("::").next().unwrap_or(path);
        let Some(variants) = enums.get(last).filter(|_| word == "use") else {
            continue;
        };
        let rest = toks[i + 2..].iter().take_while(|t| t.t != T::Semi);
        let named: Vec<&str> = rest
            .clone()
            .filter_map(|t| match &t.t {
                T::Ident(w) => Some(w.as_str()),
                _ => None,
            })
            .collect();
        let is_all = rest.clone().any(|t| t.t == T::Star);
        for v in variants {
            if is_all || named.contains(&v.as_str()) {
                opened.insert(v.clone(), format!("{last}::{v}"));
            }
        }
    }
    // What the file declares itself is meant first.
    let is_declared = |name: &str| {
        toks.windows(2).any(|w| {
            matches!(w[0].t, T::Struct | T::Enum | T::Const)
                && matches!(&w[1].t, T::Ident(n) if n == name)
        })
    };
    opened.retain(|name, _| !is_declared(name));
    opened
}

/// For each type parameter between the `<` at `open` and its `>` whether its bound says what
/// type it is.
fn told_by_bounds(toks: &[Token], open: usize) -> Vec<bool> {
    let says = |word: &str| {
        let last = word.rsplit("::").next().unwrap_or(word);
        matches!(
            last,
            "Fn" | "FnMut"
                | "FnOnce"
                | "Iterator"
                | "IntoIterator"
                | "DoubleEndedIterator"
                | "ExactSizeIterator"
                | "Into"
        ) || word.ends_with("fmt::Write")
    };
    let (mut depth, mut told) = (0, Vec::new());
    let mut names: Vec<&str> = Vec::new();
    let mut is_start = false;
    let mut is_bound = false;
    let mut end = open;
    for t in &toks[open..] {
        end += 1;
        match &t.t {
            T::Lt | T::LParen | T::LBracket => {
                depth += 1;
                is_start = depth == 1;
            }
            T::Gt | T::RParen | T::RBracket => depth -= 1,
            T::Shr => depth -= 2,
            T::Comma if depth == 1 => (is_start, is_bound) = (true, false),
            T::Colon if depth == 1 => is_bound = true,
            T::Ident(name) if is_start => {
                told.push(false);
                names.push(name);
                is_start = false;
            }
            T::Ident(w) if is_bound && depth == 1 && says(w) => {
                if let Some(last) = told.last_mut() {
                    *last = true;
                }
            }
            T::LBrace | T::Semi | T::Eof => break,
            _ => {}
        }
        if depth <= 0 {
            break;
        }
    }
    // `struct Heap<T, F> where F: Fn(&T, &T) -> bool {`
    let is_end = |t: &&Token| matches!(t.t, T::LBrace | T::Semi | T::Eof);
    let head = toks[end..].iter().take_while(|t| !is_end(t));
    let is_where = |t: &&Token| matches!(&t.t, T::Ident(w) if w == "where");
    let bounds: Vec<&T> = head.skip_while(|t| !is_where(t)).map(|t| &t.t).collect();
    let is_function =
        |word: &str| matches!(crate::defs::last_part(word), "Fn" | "FnMut" | "FnOnce");
    let (mut depth, mut of) = (0, None);
    for (i, t) in bounds.iter().enumerate().skip(1) {
        match t {
            T::Lt | T::LParen | T::LBracket => depth += 1,
            T::Gt | T::RParen | T::RBracket => depth -= 1,
            T::Shr => depth -= 2,
            T::Ident(name) if depth == 0 && bounds.get(i + 1) == Some(&&T::Colon) => {
                of = names.iter().position(|n| n == name);
            }
            T::Ident(w) if depth == 0 && is_function(w) => {
                if let Some(is) = of.and_then(|at: usize| told.get_mut(at)) {
                    *is = true;
                }
            }
            _ => {}
        }
    }
    told
}

fn given_in(toks: &[Token]) -> Vec<(String, Vec<Token>)> {
    let mut given = Vec::new();
    let mut at = 0;
    while at < toks.len() {
        if toks[at].t == T::Const {
            // `const NAME: type = value;`
            let ends = |t: &&Token| t.t != T::Semi;
            let whole = toks[at..].iter().take_while(ends).count();
            let last = (at + whole).min(toks.len() - 1);
            if let Some(T::Ident(name)) = toks.get(at + 1).map(|t| &t.t) {
                if toks[at..last].iter().any(|t| t.t == T::Assign) {
                    given.push((name.clone(), toks[at..=last].to_vec()));
                }
            }
            at = last + 1;
            continue;
        }
        if toks[at].t != T::Fn {
            at += 1;
            continue;
        }
        let stop = end_of_header(toks, at);
        if stop >= toks.len() {
            break;
        }
        let last = match toks[stop].t {
            T::LBrace => closing(toks, stop),
            _ => stop,
        };
        if let (T::LBrace, T::Ident(f)) = (&toks[stop].t, &toks[at + 1].t) {
            given.push((f.clone(), toks[at..=last].to_vec()));
        }
        at = last + 1;
    }
    given
}

/// What a function that writes for `Display` or `Debug` does, as one called `name` that gives the
/// text: `f` is the text so far.
pub(super) fn as_text(function: &mut Node, name: &str) {
    let Some(out) = function.kids[0].kids.get(1).map(|f| f.val.clone()) else {
        return;
    };
    let mut body = function.kids[3].clone();
    let span = body.span;
    super::debug::settle(&mut body, &out);
    hands_on(&mut body, &out);
    let unknown = Node::new(Kind::Type, "_", vec![]).at(span);
    let empty = Node::new(Kind::Str, "", vec![]).at(span);
    let mut body = written(body, Some(&out), true);
    let asked = format!("{out}_asked");
    let mut stmts = Vec::with_capacity(body.kids.len() + 3);
    if asks_for(&mut body, &out, &asked) {
        let format = Node::new(Kind::Call, "asked_format", vec![]).at(span);
        stmts.push(Node::new(Kind::Let, asked, vec![unknown.clone(), format]).at(span));
    }
    stmts.push(Node::new(Kind::LetMut, out.clone(), vec![unknown, empty]).at(span));
    stmts.extend(body.kids);
    stmts.push(Node::new(Kind::Var, out, vec![]).at(span));
    let string = Node::new(Kind::Type, "string", vec![]).at(span);
    string.ty.set(Ty::String);
    function.val = name.to_string();
    function.kids[0].kids.truncate(1);
    function.kids[1] = string;
    function.kids[3] = Node::new(Kind::Block, "", stmts).at(span);
}

/// What a program ends with in Rust when a function for `Display` fails, as `println!` tells it.
const FAILED: &str = "a formatting trait implementation returned an error";

/// A value of the type `fmt::Result` that has to be a success.
fn succeeds(v: Node) -> Node {
    let span = v.span;
    let why = Node::new(Kind::Str, FAILED, vec![]).at(span);
    Node::new(Kind::Call, ".expect", vec![v, why]).at(span)
}

/// Lends the text `out` to the functions that a function for `Display` hands its `f` on to, and
/// lets the program end where one of them fails: the function gives a text here.
fn hands_on(n: &mut Node, out: &str) {
    if n.kind == Kind::Lambda {
        return;
    }
    n.kids.iter_mut().for_each(|k| hands_on(k, out));
    match n.kind {
        Kind::Try => {
            let value = n.kids.swap_remove(0);
            *n = succeeds(value);
        }
        Kind::Call => {
            let first = usize::from(n.val.starts_with('.'));
            let is_it = |k: &&mut Node| k.kind == Kind::Var && k.val == out;
            for k in n.kids.iter_mut().skip(first).filter(is_it) {
                *k = Node::new(Kind::Ref, "&mut", vec![k.clone()]).at(k.span);
            }
        }
        _ => {}
    }
}

/// Reads what a function for `Display` asks `f` about the placeholder, `f.width()` and the like,
/// as questions to the variable `asked`. False when it asks nothing.
fn asks_for(n: &mut Node, out: &str, asked: &str) -> bool {
    const KNOWN: [&str; 6] = [
        ".width",
        ".precision",
        ".fill",
        ".sign_plus",
        ".alternate",
        ".sign_aware_zero_pad",
    ];
    let mut asks = false;
    for kid in &mut n.kids {
        asks |= asks_for(kid, out, asked);
    }
    let is_of_it = n.kind == Kind::Call
        && matches!(n.kids.first(), Some(f) if f.kind == Kind::Var && f.val == out);
    if is_of_it && n.kids.len() == 1 && KNOWN.contains(&n.val.as_str()) {
        n.kids[0].val = asked.to_string();
        return true;
    }
    // `self.0.fmt(f)`: the other value gets what the placeholder says.
    if is_of_it && n.val == ".write_shown" && n.kids.len() == 2 {
        let text = &mut n.kids[1];
        if text.kind == Kind::Call && text.val == ".to_string" && text.kids.len() == 1 {
            let value = text.kids.swap_remove(0);
            n.kids[1] = super::habits::looked_at(value);
            n.val = ".write_value".to_string();
        }
    }
    let count = match n.val.as_str() {
        ".pad_integral" => 4,
        ".write_value" => 2,
        name if name.starts_with(".write_as_") => 2,
        ".pad_text" | ".debug_struct" | ".debug_tuple" | ".write_debug" => 2,
        ".debug_list" | ".debug_map" => 1,
        // It is written like a map.
        ".debug_set" => {
            n.val = ".debug_map".to_string();
            1
        }
        _ => 0,
    };
    if is_of_it && n.kids.len() == count && count > 0 {
        let variable = Node::new(Kind::Var, asked, vec![]).at(n.span);
        n.kids
            .push(Node::new(Kind::Ref, "&", vec![variable]).at(n.span));
        return true;
    }
    asks
}

/// The block without the `Ok(())` it gives, and with the text in every `return`, if there is one
/// to give. `is_last` is whether the function is over after it.
fn written(mut block: Node, out: Option<&str>, is_last: bool) -> Node {
    let count = block.kids.len();
    let mut stmts = Vec::with_capacity(count);
    for (i, s) in mem::take(&mut block.kids).into_iter().enumerate() {
        match s.kind {
            Kind::Return => {
                let span = s.span;
                stmts.extend(s.kids.into_iter().filter_map(|v| done(v, out)));
                let text = out.map(|out| Node::new(Kind::Var, out, vec![]).at(span));
                stmts.push(Node::new(Kind::Return, "", text.into_iter().collect()).at(span));
            }
            _ if is_last && i + 1 == count => stmts.extend(done(s, out)),
            _ => stmts.push(inside(s, out, false)),
        }
    }
    block.kids = stmts;
    block
}

/// A statement with its blocks changed.
fn inside(mut s: Node, out: Option<&str>, is_last: bool) -> Node {
    let kind = s.kind;
    s.kids = mem::take(&mut s.kids)
        .into_iter()
        .map(|k| match k.kind {
            Kind::Block => written(k, out, is_last),
            Kind::Arm | Kind::If | Kind::Labeled | Kind::While => inside(k, out, is_last),
            // `let Some(x) = first else { return f.pad("none") };`
            Kind::Match if matches!(kind, Kind::Let | Kind::LetMut | Kind::LetTuple) => {
                inside(k, out, false)
            }
            _ => k,
        })
        .collect();
    s
}

/// What a value of the type `fmt::Result` does, if it does anything.
fn done(v: Node, out: Option<&str>) -> Option<Node> {
    let span = v.span;
    match v.kind {
        Kind::Call if v.val == "ok" => None,
        Kind::Call if v.val == "err" => {
            let why = Node::new(Kind::Str, FAILED, vec![]).at(span);
            let stop = Node::new(Kind::Call, "panic", vec![why]).at(span);
            Some(Node::new(Kind::ExprStmt, "", vec![stop]).at(span))
        }
        Kind::If | Kind::Match => Some(inside(v, out, true)),
        // `self.write_to(f)`
        Kind::Call | Kind::Var if !super::habits::writes(&v) && !super::debug::ends(&v) => {
            Some(Node::new(Kind::ExprStmt, "", vec![succeeds(v)]).at(span))
        }
        _ if is_value(&v) => Some(Node::new(Kind::ExprStmt, "", vec![v]).at(span)),
        _ => Some(inside(v, out, false)),
    }
}

/// A lambda that does nothing but write, whatever way it takes, as one that gives nothing:
/// `|x| write!(f, "{x}")` or `|x| { if x > 0 { write!(f, "+")?; } Ok(()) }`; and whether it is one.
/// What is written to ends the program itself when that fails.
pub(super) fn only_writes(mut lambda: Node) -> (Node, bool) {
    fn returned<'n>(n: &'n Node, found: &mut Vec<&'n Node>) {
        match n.kind {
            Kind::Lambda => {}
            Kind::Return => found.extend(n.kids.first()),
            _ => n.kids.iter().for_each(|k| returned(k, found)),
        }
    }
    if lambda.kind != Kind::Lambda {
        return (lambda, false);
    }
    let mut found = Vec::new();
    if let Some(body) = lambda.kids.last() {
        crate::ast::ends_of(body, &mut found);
        returned(body, &mut found);
    }
    let is_nothing = |v: &Node| v.kind == Kind::Var && v.val == crate::ast::NOTHING;
    let is_done =
        |v: &&Node| v.kind == Kind::Call && v.val == "ok" && v.kids.iter().all(is_nothing);
    let writes = found.iter().any(|v| super::habits::writes(v));
    if !writes || !found.iter().all(|v| is_done(v) || super::habits::writes(v)) {
        return (lambda, false);
    }
    if let Some(body) = lambda.kids.pop() {
        lambda.kids.push(written(body, None, true));
    }
    (lambda, true)
}

/// Type parameters without what they have to have, which says nothing in a type.
pub(super) fn without_bounds(mut generics: Node) -> Node {
    let others = |p: &&mut Node| !super::lengths::is_number(p);
    let bounds = generics.kids.iter_mut().filter(others);
    bounds.for_each(|p| p.kids.clear());
    generics
}

impl Parser {
    /// What a file declares can matter before the place where it does. Most files have
    /// little of that, so one look at every token says what to look for.
    pub(super) fn look_ahead(&mut self) {
        let (mut has_types, mut has_traits, mut has_uses, mut has_aliases) =
            (false, false, false, false);
        let mut function = 0;
        let mut counts = false;
        let mut has_from = false;
        let mut constants = Vec::new();
        // `type Number = f64;`
        let named = |w: &[Token]| match (&w[0].t, &w[1].t) {
            (T::Ident(w), T::Ident(name)) if w == "type" => Some(name.clone()),
            _ => None,
        };
        let other_names: Vec<String> = self.toks.windows(2).filter_map(named).collect();
        for (i, t) in self.toks.iter().enumerate() {
            match &t.t {
                T::Arrow => {
                    // `-> &mut T`, `-> Option<&'a mut T>`
                    let ret = self.toks[i..]
                        .iter()
                        .take_while(|t| t.t != T::LBrace)
                        .take(12);
                    if ret.clone().any(|t| t.t == T::Amp) && ret.clone().any(|t| t.t == T::Mut) {
                        if let Some(T::Ident(name)) = self.toks.get(function + 1).map(|t| &t.t) {
                            let own = name.rsplit("::").next().unwrap_or(name);
                            self.lenders.push(own.to_string());
                        }
                    }
                }
                T::Const => constants.push(i),
                T::Struct | T::Enum => {
                    has_types |= t.t == T::Struct;
                    if let Some(T::Ident(name)) = self.toks.get(i + 1).map(|t| &t.t) {
                        self.derived.extend(compared(&self.toks[..i], name));
                        self.own_types.push(name.clone());
                        self.beside.declares(name);
                        if self.toks.get(i + 2).is_some_and(|t| t.t == T::Lt) {
                            let told = told_by_bounds(&self.toks, i + 2);
                            if told.contains(&true) {
                                self.told.insert(name.clone(), told);
                            }
                        }
                    }
                }
                T::Ident(w) => match w.as_str() {
                    "trait" => has_traits = true,
                    "use" => has_uses = true,
                    "type" => has_aliases = true,
                    "clone" => self.keeps_stars |= is_of_what_is_behind(&self.toks[..i]),
                    w if w.ends_with("From") => has_from = true,
                    w if w.ends_with("Deref") => self.beside.leads = true,
                    // `hasher.write_u32(n)`
                    w if w.contains(".write_") => {
                        let last = w.rsplit('.').next().unwrap_or(w);
                        self.written_parts.push(last.to_string());
                    }
                    w if handles::is_cell(w) => {
                        self.has_cells = true;
                        self.keeps_stars |= handles::is_hint(w);
                    }
                    w if handles::is_hint(w) => self.keeps_stars = true,
                    w if w.ends_with("Occupied") || w.ends_with("_entry") => {
                        self.has_entries = true
                    }
                    w if super::maps::MATTERS_FOR.iter().any(|f| w.ends_with(f)) => counts = true,
                    w => self.has_channels |= w.ends_with("hannel") || w.ends_with("eceiver"),
                },
                T::Fn => {
                    function = i;
                    // `fn <u8>::from_text(..)`
                    if let (Some(T::Lt), Some(T::Ident(own))) = (
                        self.toks.get(i + 1).map(|t| &t.t),
                        self.toks.get(i + 6).map(|t| &t.t),
                    ) {
                        self.beside.says(own);
                        has_from |= own.starts_with("from_");
                    }
                    if let Some(T::Ident(name)) = self.toks.get(i + 1).map(|t| &t.t) {
                        let own = name.rsplit("::").next().unwrap_or(name);
                        if super::hashing::takes_any_range(&self.toks[i..]) {
                            self.bounded.push(own.to_string());
                        }
                        self.beside.next |= own == "next";
                        self.beside.leads |= own == "deref";
                        if self.toks.get(i + 2).is_some_and(|t| t.t == T::Lt) {
                            self.beside.typed.push(own.to_string());
                        }

                        self.beside.iter |= own == "iter";
                        let is_copy = own == "clone" && !self.beside.plain_copies;
                        // `fn Name::clone(..)`, as it is called when it was read once.
                        let of = name.rsplit_once("::").map(|(of, _)| of.to_string());
                        if is_copy && (of.is_some() || in_clone(&self.toks[..i])) {
                            let of = of.or_else(|| type_before(&self.toks[..i]));
                            self.counted.extend(of);
                            (self.beside.ends, self.beside.copies) = (true, true);
                        }
                        if own == "drop" {
                            self.beside.ends = true;
                            // `impl Drop for Name { fn drop`, `fn Name::drop`
                            let before = &self.toks[i.saturating_sub(24)..i];
                            let of = before.iter().rposition(|t| t.t == T::For);
                            let of = of.and_then(|at| before.get(at + 1)).map(|t| &t.t);
                            let of = match (name.split_once("::"), of) {
                                (Some((of, _)), _) => Some(of),
                                (None, Some(T::Ident(of))) => Some(of.as_str()),
                                _ => None,
                            };
                            self.ended.extend(of.map(str::to_string));
                        }
                        self.beside.assigns |= own.ends_with("_assign");
                        self.beside.assigns_number |= own.ends_with("_assign")
                            && operators::is_number_assigned(&self.toks[i..], &other_names);
                        self.beside.has_function(own);
                        self.beside.says(own);
                        self.functions.push(super::marks::plain(own));
                    }
                }
                _ => {}
            }
        }
        self.is_rust = self.beside.copies && super::own_functions::is_rust(&self.toks);
        self.several = self.beside.several.iter().cloned().collect();
        self.beside.maps = self.beside.maps || counts && super::maps::says_map(&self.toks);
        (self.sockets, self.readers) = super::sockets::look(&self.toks);
        self.streams = super::streams::look(&self.toks);
        if self.beside.leads {
            self.beside.has_lead();
            self.cloned = super::leads::cloned(&self.toks);
            self.lent_there = super::leads::lent_there(&self.toks);
        }
        if has_from {
            let made = super::by_argument::made_types(&self.toks);
            self.beside.has_made(made);
        }
        self.read_numbers(&constants);
        self.read_constants(&constants);
        if !self.beside.library {
            self.read_defaults();
        }
        if has_aliases {
            self.read_aliases();
            if !self.defaults.is_empty() {
                self.read_defaults();
            }
            self.read_given_types();
        }
        if has_traits {
            self.traits = read_traits(&self.toks);
            if !self.beside.library {
                self.read_function_traits();
            }
            for (name, given) in &self.traits {
                self.beside.declares_trait(name);
                let functions = given.asks.iter();
                functions.for_each(|a| self.beside.asks_for(&a.name));
            }
            self.several
                .extend(super::several::look(&self.toks, &self.traits));
            let named = self.several.iter().map(|(_, name)| name.clone());
            self.beside.by_trait.extend(named);
        }
        if has_types {
            self.fields = read_fields(&self.toks);
            for (at, w) in self.toks.windows(3).enumerate() {
                if let (T::Ident(name), T::Colon, T::LBracket) = (&w[0].t, &w[1].t, &w[2].t) {
                    // `[T; 4]` says how many there are; `[T]` is a list of any length.
                    if has_length(&self.toks[at + 3..]) {
                        self.array_fields.push(name.clone());
                    }
                }
            }
        }
        if has_uses {
            self.opened = read_opened(&self.toks);
        }
    }

    /// Whether the program declares a trait of this name.
    fn is_own_trait(&self, name: &str) -> bool {
        self.beside.traits.iter().any(|t| t == name)
    }

    /// Whether it is no name of a trait of the program.
    pub(super) fn is_of_library(&self, name: &str) -> bool {
        const OTHERS: [&str; 7] = [
            "Display", "Debug", "ToString", "Error", "Read", "Write", "BufRead",
        ];
        let last = crate::defs::last_part(name);
        let is_known =
            EVERY_TYPE.contains(&last) || CALCULATES.contains(&last) || OTHERS.contains(&last);
        name.is_empty() || is_known && !self.is_own_trait(last)
    }

    /// Refuses a trait that a type cannot have functions for.
    pub(super) fn known_trait(&self, name: &str) -> R<()> {
        if !UNKNOWN.contains(&name) || self.is_own_trait(name) {
            return Ok(());
        }
        self.err(
            "E0002",
            format!("`{name}` cannot be written for a type, since a `HashMap` here has the hasher of the library; make the hasher where it is used, as in `let mut hasher = Fnv::default();`"),
        )
    }

    /// The functions that the trait `name<args>` has bodies for and that are not among
    /// `items`.
    pub(super) fn functions_given(
        &mut self,
        name: &str,
        args: &[Ty],
        items: &[Node],
    ) -> R<Vec<Node>> {
        let given = self.traits.get(name).cloned().unwrap_or_default();
        let outer = self.aliases.clone();
        for (own, ty) in given.generics.into_iter().zip(args) {
            self.aliases.insert(own, (vec![], *ty));
        }
        let mut more = Vec::new();
        for (function, mut toks) in given.functions {
            if items.iter().any(|i| i.val == function) {
                continue;
            }
            let end = toks.last().map_or(0, |t| t.end);
            toks.push(Token {
                t: T::Eof,
                start: end,
                end,
                comments: Vec::new(),
            });
            self.with_other_names(&mut toks);
            let known = typed_self(&toks);
            // The same place in the file, so an error is shown where the trait is.
            let rest = mem::replace(&mut self.toks, toks);
            let pos = mem::replace(&mut self.pos, 0);
            let item = self.item();
            self.toks = rest;
            self.pos = pos;
            let mut item = item?;
            if let Some((ty, _)) = &self.of_type {
                name_traits(&mut item, known, *ty, name, &self.traits, &self.several);
            }
            more.push(item);
        }
        self.aliases = outer;
        Ok(more)
    }

    /// Gives the type parameters of a function that a trait has a body for other names where the
    /// `impl` around it uses the same: `fn and<V>(self, other: V)` for an `impl<V> .. for V`.
    fn with_other_names(&self, toks: &mut [Token]) {
        let taken: Vec<&str> = match &self.of_type {
            Some((_, generics)) => generics.iter().map(|g| g.val.as_str()).collect(),
            None => return,
        };
        if taken.is_empty() || toks.get(2).is_none_or(|t| t.t != T::Lt) {
            return;
        }
        let own: Vec<String> = super::type_params::names_between(toks, 2)
            .0
            .into_iter()
            .map(str::to_string)
            .collect();
        for name in own.iter().filter(|n| taken.contains(&n.as_str())) {
            let is_free = |new: &String| !taken.contains(&&**new) && !own.contains(new);
            let Some(new) = (2..).map(|i| format!("{name}{i}")).find(is_free) else {
                continue;
            };
            for t in toks.iter_mut() {
                if let T::Ident(word) = &mut t.t {
                    let rest = word.strip_prefix(name.as_str());
                    if let Some(rest) = rest.filter(|r| r.is_empty() || r.starts_with("::")) {
                        *word = format!("{new}{rest}");
                    }
                }
            }
        }
    }

    /// `trait Name<T>: Other { fn f(&self); .. }`. A function with a body belongs to each type
    /// that has none of its own, so here only what it takes and gives is left of it.
    pub(super) fn trait_item(&mut self) -> R<Node> {
        let (_, start, _) = self.bump()?;
        let (name, _, _) = self.ident("a trait name")?;
        let generics = self.generics()?.map(without_bounds);
        let from = self.last_end;
        let above = match self.eat(&T::Colon)? {
            true => {
                let bounds = self.bounds()?;
                let mut above = bounds.traits;
                if bounds.is_any {
                    let any =
                        Node::new(Kind::Type, "Any", vec![]).at(self.span(from, self.last_end));
                    any.ty.set(ANY);
                    above.push(any);
                }
                above
            }
            false => Vec::new(),
        };
        let above = Node::new(Kind::Bounds, "", above).at(self.span(from, self.last_end));
        self.skip_where()?;
        self.expect(T::LBrace)?;
        let outer = self.of_type.replace((Ty::named(SELF), Vec::new()));
        let mut kids = vec![above];
        while *self.peek() != T::RBrace {
            if *self.peek() == T::Eof {
                let msg = "expected `}` to close the trait, found end of input".to_string();
                return self.err("E0002", msg);
            }
            kids.push(self.commented(Self::trait_member)?);
        }
        self.of_type = outer;
        let end_comments = self.take_comments();
        let (_, end) = self.expect(T::RBrace)?;
        kids.extend(generics);
        Ok(Node::new(Kind::Trait, name, kids)
            .at(self.span(start, end))
            .with_end_comments(end_comments))
    }

    /// What a trait asks for: `fn f(&self) -> T;`, `const N: T;` or `type T;`
    fn trait_member(&mut self) -> R<Node> {
        while *self.peek() == T::Hash {
            self.attribute()?;
        }
        let start = self.cur().start;
        if self.is_word("type") {
            self.bump()?;
            let (name, _, _) = self.ident("a type name")?;
            while !matches!(self.peek(), T::Semi | T::Eof) {
                self.bump()?;
            }
            let (_, end) = self.expect(T::Semi)?;
            return Ok(Node::new(Kind::TypeParam, name, vec![]).at(self.span(start, end)));
        }
        if self.eat(&T::Const)? {
            let (name, _, _) = self.ident("a constant name")?;
            self.expect(T::Colon)?;
            let ty = self.type_node(super::habits::kept)?;
            if self.eat(&T::Assign)? {
                self.expr(0)?;
            }
            let (_, end) = self.expect(T::Semi)?;
            return Ok(Node::new(Kind::Const, name, vec![ty]).at(self.span(start, end)));
        }
        if *self.peek() != T::Fn {
            let msg = format!(
                "a trait holds functions, constants and types, found {}",
                self.peek().describe()
            );
            return self.err("E0002", msg);
        }
        let aliases = self.aliases.clone();
        let header = self.header()?;
        self.aliases = aliases;
        self.apart.clear();
        self.retargeted.clear();
        self.arrays.clear();
        if *self.peek() == T::LBrace {
            // It was read already, with its comments.
            let comments = self.loose.len();
            let end = closing(&self.toks, self.pos);
            while self.pos <= end && *self.peek() != T::Eof {
                self.bump()?;
            }
            self.loose.truncate(comments);
        } else {
            self.expect(T::Semi)?;
        }
        let mut kids = vec![header.params, header.ret, header.effects];
        kids.extend(header.generics);
        Ok(Node::new(Kind::Fn, header.name, kids).at(self.span(start, self.last_end)))
    }

    /// The type of a value that is only known to have some traits.
    pub(super) fn object_type(&mut self, is_impl: bool) -> R<Ty> {
        let start = self.cur().start;
        let bounds = self.bounds()?;
        self.of_iterator = bounds.is_iterator;
        if let Some(ty) = bounds.ty {
            return Ok(ty);
        }
        let written = bounds.traits.iter().find_map(|t| t.ty.get());
        let every = bounds.of_every.clone();
        let is_any = bounds.is_any;
        let own = bounds.own();
        if let (true, Some(params)) = (is_impl, &mut self.anonymous) {
            // `x: impl Shape` is `x: T` of a function with a type parameter `T: Shape`.
            let taken = |name: &str| {
                let is_it = |p: &Node| p.val == name;
                let of_type = self.of_type.as_ref().map_or(&[][..], |(_, all)| all);
                params.iter().chain(of_type).any(is_it) || self.fields.contains_key(name)
            };
            let names = ["T", "U", "V", "W", "X", "Y", "Z"];
            if let Some(name) = names.into_iter().find(|n| !taken(n)) {
                let span = Span {
                    file: self.file,
                    start,
                    end: self.last_end,
                };
                params.push(Node::new(Kind::TypeParam, name, own).at(span));
                return Ok(Ty::named(name));
            }
        }
        match (own.as_slice(), written) {
            ([], _) if is_any => Ok(ANY),
            ([one], _) => Ok(one.ty.get().unwrap_or(DEBUG)),
            ([], Some(shown)) => Ok(shown),
            ([], None) => {
                let name = every.unwrap_or_default();
                let msg = format!("`{name}` says nothing here, since every type has it; an `enum` holds a value of one of several types, and `<T>` after the name of a function takes any");
                self.err("E0005", msg)
            }
            (several, _) => {
                let names: Vec<&str> = several.iter().map(|n| n.val.as_str()).collect();
                let msg = format!(
                    "a `dyn` names one trait; declare one that has them all, as in `trait Both: {} {{}}`",
                    names.join(" + ")
                );
                self.err("E0005", msg)
            }
        }
    }

    /// `A + B` after a type parameter or before what a value can do.
    pub(super) fn bounds(&mut self) -> R<Bounds> {
        let mut found = Bounds::default();
        let (mut is_once, mut is_kept) = (false, false);
        let mut is_changing = false;
        loop {
            match self.peek() {
                T::Ident(w) => match w.rsplit("::").next() {
                    Some("FnOnce") => is_once = true,
                    Some("FnMut") => is_changing = true,
                    Some("Clone" | "Copy") if is_changing => {
                        let msg = "a copy of a function that changes something would change the same here; call the function that makes it once more instead".to_string();
                        return self.err("E0005", msg);
                    }
                    Some("Send") => is_kept = true,
                    _ => {}
                },
                T::Label(l) => is_kept |= l == "static",
                _ => {}
            }
            self.bound(&mut found)?;
            if !self.eat(&T::Plus)? {
                break;
            }
        }
        if let (Some(f @ Ty::Fn(..)), true, true) = (found.ty, is_once, is_kept) {
            // One that goes to another thread or outlives its place owns what it uses.
            found.ty = Some(Ty::with_args("once", &[f]));
        }
        Ok(found)
    }

    fn bound(&mut self, found: &mut Bounds) -> R<()> {
        // `for<'a> Fn(&'a T)`
        if self.eat(&T::For)? {
            self.expect(T::Lt)?;
            while self.skip_lifetime()? {
                self.eat(&T::Comma)?;
            }
            self.expect(T::Gt)?;
        }
        self.eat(&T::Question)?;
        if self.skip_lifetime()? {
            return Ok(());
        }
        let (path, start, _) = self.path("a trait")?;
        let name = path.rsplit("::").next().unwrap_or(&path);
        let is_of_rust = match path.split_once("::") {
            Some((module, _)) => OF_RUST.contains(&module),
            None => !self.is_own_trait(name),
        };
        if matches!(name, "Fn" | "FnMut" | "FnOnce") {
            let ty = self.function_type()?;
            found.ty.get_or_insert(ty);
            return Ok(());
        }
        let mut args = Vec::new();
        // `Shape<Unit = Meters>` of a trait of the program, behind all others.
        let mut said = Vec::new();
        if self.eat(&T::Lt)? {
            while !matches!(self.peek(), T::Gt | T::Shr | T::Ge) {
                // `Item = T`, `Output = T`
                let mut of = None;
                if matches!(self.peek(), T::Ident(_)) && *self.peek2() == T::Assign {
                    if let T::Ident(name) = self.bump()?.0 {
                        of = (!is_of_rust).then_some(name);
                    }
                    self.bump()?;
                }
                if !self.skip_lifetime()? {
                    let ty = match self.list_of_any_length()? {
                        Some(list) => list,
                        None => match self.number_arg()? {
                            Some(number) => number,
                            None => super::habits::kept(self.type_value()?),
                        },
                    };
                    match of {
                        Some(name) => said.push(crate::projected::said(&name, ty)),
                        None => args.push(ty),
                    }
                }
                if !self.eat(&T::Comma)? {
                    break;
                }
            }
            self.close_angle()?;
        }
        if !is_of_rust {
            args = self.with_defaults(name, args);
        }
        args.extend(said);
        let of_functions = self.by_functions.get(name).filter(|_| !is_of_rust);
        let of_functions = of_functions.and_then(|of| of.with(&args));
        let is = match (name, args.as_slice()) {
            _ if !is_of_rust => of_functions,
            ("Iterator" | "IntoIterator" | "DoubleEndedIterator" | "ExactSizeIterator", [item]) => {
                found.is_iterator = name != "IntoIterator";
                Some(Ty::Vec(item.leak()))
            }
            ("Into", [ty]) => Some(*ty),
            // What a program writes to is a string or, far more often, its output.
            ("Write", []) if path.contains("fmt") || self.streams.is_text => Some(Ty::String),
            ("Borrow", [of]) => {
                found.seen_as = Some(*of);
                None
            }
            // Whatever hasher there is, a type tells it the same.
            ("Hasher", []) if self.in_hash => Some(Ty::named("DefaultHasher")),
            ("Hasher", []) => {
                let msg = "a function for any `Hasher` cannot be written here, only the `hash` of an `impl Hash`; write it for the type of the hasher, as in `state: &mut DefaultHasher`";
                return self.err("E0005", msg.to_string());
            }
            ("RangeBounds", [of]) => {
                let end = Ty::with_args("Bound", &[*of]);
                Ty::tuple(&[end, end])
            }
            // `Box<dyn Error>`
            ("Error", []) => Some(ERROR),
            ("AsRef", [Ty::String]) => Some(STR_REF),
            // `AsRef<[u8]>`: whatever is a list of them, or a text for its bytes.
            ("AsRef", [Ty::Vec(elem)]) => Some(Ty::Slice(elem, false)),
            ("AsMut", [Ty::Vec(elem)]) => Some(Ty::Slice(elem, true)),
            ("AsRef", [path @ Ty::Named(of, _)]) if of.rsplit("::").next() == Some("Path") => {
                Some(Ty::Ref(path.leak(), false))
            }
            _ => None,
        };
        let named = match name {
            _ if of_functions.is_some() => vec![],
            _ if !is_of_rust => vec![Ty::Dyn(crate::types::intern(&path), Ty::leak_all(&args))],
            _ if is.is_some() && name != "Error" => vec![],
            "Display" | "ToString" => vec![DISPLAY],
            // Only numbers have operators that work the same for all of them.
            _ if CALCULATES.contains(&name) => vec![NUMERIC],
            "Debug" => vec![DEBUG],
            "Write" | "Read" | "BufRead" => self.stream_trait(name).into_iter().collect(),
            // What a trait that builds on it can count on.
            "Error" => vec![DISPLAY, DEBUG],
            _ if EVERY_TYPE.contains(&name) || path.contains("::") => {
                found.is_any |= name == "Any";
                found.of_every = Some(name.to_string());
                vec![]
            }
            _ => vec![Ty::Dyn(crate::types::intern(&path), Ty::leak_all(&args))],
        };
        if let Some(ty) = is {
            found.converts |= name == "Into";
            found.ty.get_or_insert(ty);
        }
        let span = self.span(start, self.last_end);
        for of in named {
            let text = of.name();
            let node = Node::new(Kind::Type, text.trim_start_matches("dyn "), vec![]).at(span);
            node.ty.set(of);
            found.traits.push(node);
        }
        Ok(())
    }

    /// `(A, B) -> C` after `fn` or `Fn`.
    pub(super) fn function_type(&mut self) -> R<Ty> {
        self.expect(T::LParen)?;
        let mut params = Vec::new();
        self.list(&T::RParen, |p| {
            params.push(p.type_value()?);
            Ok(())
        })?;
        let ret = if self.eat(&T::Arrow)? {
            super::habits::kept(self.type_value()?)
        } else {
            Ty::Unit
        };
        Ok(Ty::Fn(Ty::leak_all(&params), ret.leak()))
    }

    /// The bounds after `where` for the type parameters. They come after the types they are
    /// needed for, so they are read ahead.
    pub(super) fn bounds_ahead(&mut self) -> R<Vec<(String, Bounds)>> {
        let rest = &self.toks[self.pos..];
        let before = rest[..end_of_header(rest, 0)].iter();
        let Some(at) = before
            .enumerate()
            .find(|(_, t)| matches!(&t.t, T::Ident(w) if w == "where"))
            .map(|(i, _)| i)
        else {
            return Ok(Vec::new());
        };
        let mut p = Parser::new(rest[at + 1..].to_vec(), self.file);
        p.aliases = self.aliases.clone();
        self.lend_what_is_known(&mut p);
        p.in_hash = self.in_hash;
        let found = p.bounds_of_params();
        self.lend_what_is_known(&mut p);
        found
    }

    /// Exchanges what the file says with another parser, which has it until it is called again.
    fn lend_what_is_known(&mut self, p: &mut Parser) {
        mem::swap(&mut p.traits, &mut self.traits);
        mem::swap(&mut p.beside, &mut self.beside);
        mem::swap(&mut p.defaults, &mut self.defaults);
        mem::swap(&mut p.given, &mut self.given);
        mem::swap(&mut p.by_functions, &mut self.by_functions);
    }

    /// `T: A + B, U: C` up to the body.
    fn bounds_of_params(&mut self) -> R<Vec<(String, Bounds)>> {
        let p = self;
        let mut found = Vec::new();
        while !matches!(p.peek(), T::LBrace | T::Semi | T::Eof) {
            if *p.peek() == T::Lt {
                // `<T as FromStr>::Err: Debug` says nothing about `T`.
                let mut depth = 0;
                while depth > 0 || !matches!(p.peek(), T::Comma | T::LBrace | T::Semi | T::Eof) {
                    match p.peek() {
                        T::Lt | T::LParen => depth += 1,
                        T::Gt | T::RParen => depth -= 1,
                        T::Shr => depth -= 2,
                        T::Eof => break,
                        _ => {}
                    }
                    p.bump()?;
                }
                if !p.eat(&T::Comma)? {
                    break;
                }
                continue;
            }
            let of = p.type_value()?;
            p.expect(T::Colon)?;
            let mut bounds = p.bounds()?;
            // `E: Error` says no more than that there is a text for it.
            bounds.ty = bounds.ty.filter(|t| *t != ERROR);
            // `String: Borrow<Q>`
            if let (Some(Ty::Named(seen, [])), false) =
                (bounds.seen_as, matches!(of, Ty::Named(_, [])))
            {
                let is = Bounds {
                    ty: Some(of),
                    ..Bounds::default()
                };
                found.push((seen.to_string(), is));
            }
            if let Ty::Named(name, []) = of {
                found.push((name.to_string(), bounds));
            }
            if !p.eat(&T::Comma)? {
                break;
            }
        }
        Ok(found)
    }

    /// `where T: Bound, ..`, which was read before or says nothing.
    pub(super) fn skip_where(&mut self) -> R<()> {
        if self.is_word("where") {
            while !matches!(self.peek(), T::LBrace | T::Semi | T::Eof) {
                self.bump()?;
            }
        }
        Ok(())
    }

    /// Whether a declaration comes next. Inside of a function it is as good as one beside it.
    pub(super) fn starts_item(&self) -> bool {
        let named = matches!(self.peek2(), T::Ident(_));
        match self.peek() {
            T::Fn | T::Struct | T::Enum => named,
            T::Const => named || *self.peek2() == T::Fn,
            T::Hash => true,
            T::Ident(w) => match w.as_str() {
                "impl" => named || *self.peek2() == T::Lt,
                "static" | "trait" | "use" => named,
                "type" => {
                    let after = self.toks.get(self.pos + 2).map(|t| &t.t);
                    named && matches!(after, Some(T::Assign | T::Lt))
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// The declarations inside of a function, put aside for the file.
    pub(super) fn inner_items(&mut self) -> R<()> {
        self.skip_imports()?;
        if !self.starts_item() {
            return Ok(());
        }
        let tails = self.tails;
        let returned = self.returned.take();
        let wanted = self.wanted.take();
        let of_type = self.of_type.take();
        let known = std::mem::take(&mut self.known);
        let has_stars = std::mem::take(&mut self.has_stars);
        let items = self.in_header(false, Self::items)?;
        self.hoisted.extend(items);
        (self.tails, self.returned, self.wanted) = (tails, returned, wanted);
        self.of_type = of_type;
        self.known = known;
        self.has_stars = has_stars;
        Ok(())
    }
}
