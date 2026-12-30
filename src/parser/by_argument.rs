//! `impl TryFrom<i32> for Even` beside `impl TryFrom<&str> for Even`: one trait that a type has
//! several times, told apart by what its function takes. Here each function has a name of its
//! own, as those of operators have: `Even::try_from` and `Even::try_from_string`.
//!
//! What is lent is the value itself here, and a text is of one type, so `Sum<Money>` and
//! `Sum<&Money>` are one function. Rust programs write both, and one of them mostly hands on to
//! the other.

use std::collections::HashMap;

use crate::ast::{is_value, Kind, Node};
use crate::defs::last_part;
use crate::lexer::{Token, T};
use crate::traits::library_name;
use crate::types::Ty;

use super::conversions::words_of;
use super::habits::{kept, looked_at};
use super::handles::unstarred;
use super::{Parser, R};

/// The traits whose functions are told apart by the type argument of the trait.
const TOLD_APART: [&str; 11] = [
    "TryFrom",
    "PartialEq",
    "PartialOrd",
    "Sum",
    "Product",
    "Extend",
    "FromIterator",
    "AsRef",
    "AsMut",
    "Borrow",
    "BorrowMut",
];

/// What copies a value or hands it on as another type of the same thing.
fn is_copy(n: &Node) -> bool {
    let copies = [
        "to_string",
        ".to_string",
        "clone",
        ".clone",
        ".to_vec",
        ".into",
        ".to_owned",
        ".as_ref",
    ];
    n.kind == Kind::Call && n.kids.len() == 1 && copies.contains(&n.val.as_str())
}

/// `texts.map(|t| t.to_string())`, which copies each value and does nothing else.
fn copies_each(n: &Node) -> bool {
    let [_, each] = n.kids.as_slice() else {
        return false;
    };
    let [bind, body] = each.kids.as_slice() else {
        return false;
    };
    let mut value = match body.kids.as_slice() {
        [only] => only,
        _ => return false,
    };
    let takes = |v: &Node| v.kind == Kind::Call && v.val == "<string>::from" && v.kids.len() == 1;
    while is_copy(value) || takes(value) || value.kind == Kind::Ref {
        value = &value.kids[0];
    }
    let is_map = n.kind == Kind::Call && n.val == ".map" && each.kind == Kind::Lambda;
    is_map && value.kind == Kind::Var && value.val == bind.val
}

/// The names of a function in the order in which they are declared, for a comparison that does
/// not go by them.
#[derive(Default)]
struct Names<'n>(HashMap<&'n str, usize>);

impl<'n> Names<'n> {
    fn declare(&mut self, names: &'n str) {
        for name in crate::names::all(names) {
            let count = self.0.len();
            self.0.insert(name, count);
        }
    }

    /// `it.name` with a number for `it`.
    fn told(&self, name: &str) -> String {
        let (root, rest) = name.split_once('.').unwrap_or((name, ""));
        match self.0.get(root) {
            Some(at) => format!("#{at}.{rest}"),
            None => name.to_string(),
        }
    }

    /// The tree without copies, `&` and `*`, and with numbers for its names.
    fn sense(&mut self, n: &'n Node) -> Node {
        let is_star = n.kind == Kind::Unary && n.val == "*";
        if is_copy(n) || copies_each(n) || n.kind == Kind::Ref || is_star {
            return self.sense(&n.kids[0]);
        }
        let declares = matches!(
            n.kind,
            Kind::Bind | Kind::Param | Kind::ParamMut | Kind::ForEach
        );
        if declares {
            self.declare(&n.val);
        }
        let kids: Vec<Node> = n.kids.iter().map(|k| self.sense(k)).collect();
        if matches!(n.kind, Kind::Let | Kind::LetMut | Kind::LetTuple) {
            self.declare(&n.val);
        }
        let val = match n.kind {
            Kind::Var | Kind::Assign => self.told(&n.val),
            _ if declares => String::new(),
            _ => n.val.clone(),
        };
        // `return x;` at the end is `x`.
        match n.kind == Kind::Return && kids.len() == 1 {
            true => kids.into_iter().next().unwrap_or_else(|| n.clone()),
            false => Node::new(n.kind, val, kids),
        }
    }
}

/// What a function does, whatever it calls its parameters and whether it copies what it gets.
pub(super) fn sense(function: &Node) -> Node {
    let mut names = Names::default();
    for p in &function.kids[0].kids {
        names.declare(&p.val);
    }
    names.sense(&function.kids[3])
}

/// Whether all a function does is to call the function of the same name for what it is given:
/// `iter.copied().sum()`, `Even::try_from(text.as_str())`.
pub(super) fn hands_on(f: &Node) -> bool {
    let body: Vec<&Node> = f.kids[3].kids.iter().collect();
    let [value] = body.as_slice() else {
        return false;
    };
    let value = match value.kind {
        Kind::Return | Kind::ExprStmt => value.kids.first(),
        _ => Some(*value).filter(|v| is_value(v)),
    };
    let Some(value) = value.map(|v| unstarred(looked_at(v.clone()))) else {
        return false;
    };
    let own = last_part(&f.val);
    let calls = value.kind == Kind::Call && last_part(value.val.trim_start_matches('.')) == own;
    // `iter.into_iter().map(str::to_string).collect()` in a `from_iter` makes the same type of a
    // list of the other kind.
    let begins_with_it = || {
        let given = f.kids[0].kids.first();
        let mut at = &value;
        while at.kind == Kind::Call && at.val.starts_with('.') {
            at = &at.kids[0];
        }
        at.kind == Kind::Var && given.is_some_and(|g| g.val == at.val)
    };
    calls || own == "from_iter" && begins_with_it()
}

/// The types of the library that the file has an `impl From<..>` for, by the names that their
/// functions stand under: `<u32>`.
pub(super) fn made_types(toks: &[Token]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        let name = match &t.t {
            // `impl From<Rgb> for u32`
            T::Ident(w) if last_part(w) == "From" && i > 0 => {
                let is_impl =
                    matches!(&toks[i - 1].t, T::Ident(w) if w == "impl") || toks[i - 1].t == T::Gt;
                let head = toks[i..].iter().take_while(|t| t.t != T::LBrace);
                let head: Vec<&T> = head.map(|t| &t.t).collect();
                let at = head.iter().position(|t| **t == T::For).filter(|_| is_impl);
                match at.and_then(|at| head.get(at + 1)) {
                    Some(T::Ident(of)) => of.as_str(),
                    _ => continue,
                }
            }
            // `fn <u32>::from_Rgb(..)`
            T::Fn if toks.get(i + 1).is_some_and(|t| t.t == T::Lt) => {
                let own = toks.get(i + 6).map(|t| &t.t);
                let is_one = matches!(own, Some(T::Ident(w)) if w.starts_with("from_"));
                match toks.get(i + 2).map(|t| &t.t) {
                    Some(T::Ident(of)) if is_one => of.as_str(),
                    _ => continue,
                }
            }
            _ => continue,
        };
        if let Some(of) = of_library(name).filter(|of| !found.contains(of)) {
            found.push(of);
        }
    }
    found
}

/// `<u32>` for `u32` and `<string>` for `String`.
fn of_library(name: &str) -> Option<String> {
    let ty = match name {
        "Vec" | "vec" => return Some("<vec>".to_string()),
        _ => super::habits::type_of(name, &[]).or_else(|| Ty::parse(name))?,
    };
    library_name(ty)
}

impl Parser {
    /// `u32::from` as the function of the program that is meant by it, `<u32>::from`, in a file
    /// that has one. Which of several that is follows from the value.
    pub(super) fn made_by_program(&self, name: &str) -> Option<String> {
        let owner = name
            .strip_suffix("::from")
            .filter(|_| !self.beside.makes.is_empty())?;
        let of = of_library(owner).or_else(|| owner.starts_with('<').then(|| owner.to_string()))?;
        self.beside
            .makes
            .contains(&of)
            .then(|| format!("{of}::from"))
    }

    /// The functions of an `impl of_trait<operand> for owner`, each with a name that says what it
    /// takes if there is another one.
    pub(super) fn by_argument(
        &mut self,
        owner: &str,
        of: Ty,
        (of_trait, operand): (&str, Option<Ty>),
        items: Vec<Node>,
    ) -> R<Vec<Node>> {
        let is_own = self.beside.traits.iter().any(|t| t == of_trait);
        if !TOLD_APART.contains(&of_trait) || is_own {
            return Ok(items);
        }
        let compares = matches!(of_trait, "PartialEq" | "PartialOrd");
        let given = kept(operand.unwrap_or(of)).target();
        // `==` with a value of another type is never the one with a value of the same type.
        let is_other = compares && given != of;
        let mut out = Vec::with_capacity(items.len());
        for mut f in items {
            if f.kind != Kind::Fn || compares && !matches!(&*f.val, "eq" | "partial_cmp") {
                out.push(f);
                continue;
            }
            let full = format!("{owner}::{}", f.val);
            let known = self.operands.entry(full.clone()).or_default();
            if let Some((_, first)) = known.iter_mut().find(|(ty, _)| *ty == given) {
                if hands_on(&f) || sense(first).same_tree(&sense(&f)) {
                    continue;
                }
                if hands_on(first) {
                    f.val.clone_from(&first.val);
                    self.superseded.push(format!("{owner}::{}", f.val));
                    *first = f.clone();
                    out.push(f);
                    continue;
                }
                let msg = format!(
                    "two ways to do `{}` of `{of_trait}` for a `{owner}` with a `{}`: a borrow and the value itself are one here, and so are a `&str` and a `String`, so one `impl` is enough for both",
                    f.val,
                    given.name()
                );
                return self.err("E0103", msg);
            }
            if !known.is_empty() || is_other {
                f.val = format!("{}_{}", f.val, words_of(given));
            }
            known.push((given, f.clone()));
            out.push(f);
        }
        Ok(out)
    }

    /// Leaves out the functions that another one took the place of, which was read later.
    pub(super) fn without_superseded(&mut self, items: &mut Vec<Node>, module: &str) {
        for name in std::mem::take(&mut self.superseded) {
            let name = match module.is_empty() {
                true => name,
                false => format!("{module}::{name}"),
            };
            let is_it = |i: &Node| i.kind == Kind::Fn && i.val == name;
            if let Some(at) = items.iter().position(is_it) {
                items.remove(at);
            }
        }
    }
}
