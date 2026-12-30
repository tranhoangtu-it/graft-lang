//! `mod name { .. }` inside of a file.
//!
//! A file is read as if there were no such modules: what they declare stands beside everything
//! else, and all that is known about a file is true for them too. For that, every name that the
//! file declares bears a mark while it is read, `double__in1__`, which says the module, so the
//! same name in two of them is two names. What `use`, `self::`, `super::` and `crate::` say is
//! worked out here, wherever a name stands. When an item is read, the marks are taken off and
//! each name is written as it is seen from there: `double` in its own module and
//! `shapes::double` elsewhere.

use std::collections::{HashMap, HashSet};

use crate::ast::{Kind, Node};
use crate::lexer::{SyntaxError, Token, T};
use crate::types::{intern, Ty};

use super::locals::Locals;

/// What a path to something in the same program can start with.
const HERE: [&str; 3] = ["self", "super", "crate"];

/// The libraries of Rust.
const OF_RUST: [&str; 3] = ["std", "core", "alloc"];

/// Names that Rust knows everywhere, so that one of the program is meant only where it was
/// declared or imported.
const ALWAYS: [&str; 16] = [
    "Option", "Some", "None", "Result", "Ok", "Err", "Vec", "String", "Box", "Drop", "drop",
    "Iterator", "ToString", "Clone", "Default", "Into",
];

/// Functions of Rust's library that programs often have as well. Another file can have one, which
/// is seen from a module.
pub(super) const OFTEN_OWN: [&str; 4] = ["max", "min", "replace", "take"];

/// The beginning of a mark. A file with this in a name of its own gets the other one.
const MARKS: [&str; 2] = ["__in", "__of"];

/// Ends a mark.
const END: &str = "__";

/// What a file declares under a name.
#[derive(Default, Clone)]
struct Declared {
    /// Those of an enum.
    variants: Vec<String>,
    /// A path can go on from it, as from a type.
    is_type: bool,
    /// It can be called or is a value: a function or a struct without names for its fields.
    is_value: bool,
}

/// What a name is asked for. A type and a function can have the same one.
#[derive(Clone, Copy, PartialEq)]
enum For {
    /// What follows in the path is in it.
    More,
    Call,
    Any,
}

/// A name that a `use` gives.
struct Import {
    /// `*` for all names that are there.
    name: String,
    path: Vec<String>,
    /// The tokens it is for, if it stands in a block.
    within: Option<(usize, usize)>,
    at: (u32, u32),
    /// What it stands for, once that is known.
    means: Option<Meaning>,
}

#[derive(Default)]
struct Module {
    /// The names on the way to it from the root of the file.
    path: Vec<String>,
    parent: Option<usize>,
    declared: HashMap<String, Declared>,
    inside: HashMap<String, usize>,
    imports: Vec<Import>,
    /// The module that what it declares belongs to: tests stand beside what they test.
    belongs_to: usize,
}

/// What a path stands for.
#[derive(Clone, Debug, PartialEq)]
enum Meaning {
    /// Something the file declares, and what follows its name in the path.
    Item(usize, String, Vec<String>),
    Module(usize),
    /// A path from the root of the program into another file.
    Outside(Vec<String>),
    OfRust(Vec<String>),
}

/// The modules in a file. The first is the file itself.
pub(super) struct Modules {
    all: Vec<Module>,
    /// Where the text of each starts and ends, in their order. One can be there in parts.
    places: Vec<(u32, u32, usize)>,
    mark: &'static str,
    /// The module the file is, by its parts.
    file: Vec<String>,
}

/// What stands around a token.
#[derive(Clone, Copy, PartialEq)]
enum Around {
    Module(usize),
    /// An `impl` or a `trait`, whose functions belong to a type.
    Type,
    Enum,
    Brace,
    Other,
}

fn word(t: Option<&Token>) -> Option<&str> {
    match t.map(|t| &t.t) {
        Some(T::Ident(w)) => Some(w),
        _ => None,
    }
}

fn is_word_at(toks: &[Token], at: usize, own: &str) -> bool {
    word(toks.get(at)) == Some(own)
}

/// Whether a path says where it starts, as in `super::name`.
pub(super) fn is_from_here(path: &str) -> bool {
    path.split_once("::")
        .is_some_and(|(first, _)| HERE.contains(&first))
}

/// Where the block ends that `at` is in, or the file.
fn end_of_block(toks: &[Token], at: usize) -> usize {
    let mut open = 0usize;
    for (i, t) in toks.iter().enumerate().skip(at) {
        match t.t {
            T::LBrace => open += 1,
            T::RBrace if open == 0 => return i,
            T::RBrace => open -= 1,
            _ => {}
        }
    }
    toks.len()
}

/// The names that a `use` gives. `at` is the first token after it, and in the end the `;`.
fn imported(
    toks: &[Token],
    at: &mut usize,
    prefix: &[String],
    out: &mut Vec<(String, Vec<String>)>,
) {
    let mut path = prefix.to_vec();
    let mut alias = None;
    let mut is_group = false;
    while let Some(t) = toks.get(*at) {
        match &t.t {
            T::Ident(w) if w == "as" => {
                *at += 1;
                alias = word(toks.get(*at)).map(str::to_string);
            }
            T::Ident(w) => path.extend(w.split("::").filter(|p| !p.is_empty()).map(str::to_string)),
            T::Colon => {}
            T::Star => {
                out.push(("*".to_string(), path.clone()));
                is_group = true;
            }
            T::LBrace => {
                is_group = true;
                *at += 1;
                while !matches!(
                    toks.get(*at).map(|t| &t.t),
                    None | Some(T::RBrace | T::Semi | T::Eof)
                ) {
                    imported(toks, at, &path, out);
                    if toks.get(*at).is_some_and(|t| t.t == T::Comma) {
                        *at += 1;
                    }
                }
                if toks.get(*at).is_none_or(|t| t.t != T::RBrace) {
                    return;
                }
            }
            _ => break,
        }
        *at += 1;
    }
    if is_group {
        return;
    }
    // `{self, Name}`: the module itself.
    if path.len() > 1 && path.last().is_some_and(|l| l == "self") {
        path.pop();
    }
    if let Some(last) = path.last().cloned() {
        out.push((alias.unwrap_or(last), path));
    }
}

/// The variants of the enum whose `{` is at `open`.
fn variants_of(toks: &[Token], open: usize) -> Vec<String> {
    let mut depth = 0;
    let mut names = Vec::new();
    for i in open..toks.len() {
        match &toks[i].t {
            T::LBrace | T::LParen | T::LBracket => depth += 1,
            T::RBrace | T::RParen | T::RBracket => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            T::Ident(w)
                if depth == 1 && matches!(toks[i - 1].t, T::LBrace | T::Comma | T::RBracket) =>
            {
                names.push(w.clone());
            }
            _ => {}
        }
    }
    names
}

/// What the first look at the tokens finds.
struct Look {
    modules: Modules,
    /// For every token the module it is in.
    module: Vec<usize>,
    /// Names that belong to something else: a field, a variant, a function of a type.
    is_member: Vec<bool>,
    is_out: Vec<bool>,
}

impl Look {
    /// `tests` are the places of modules for tests.
    fn at(
        toks: &[Token],
        file: &str,
        tests: &[u32],
        mark: &'static str,
    ) -> Result<Look, SyntaxError> {
        let file = file.split("::").filter(|p| !p.is_empty());
        let mut look = Look {
            modules: Modules {
                all: vec![Module::default()],
                places: Vec::new(),
                mark,
                file: file.map(str::to_string).collect(),
            },
            module: vec![0; toks.len()],
            is_member: vec![false; toks.len()],
            is_out: vec![false; toks.len()],
        };
        let mut open: Vec<Around> = vec![Around::Module(0)];
        let mut current = 0;
        let mut next = Around::Brace;
        let mut skip_to = 0;
        for i in 0..toks.len() {
            look.module[i] = current;
            if i < skip_to {
                continue;
            }
            let around = open.last().copied().unwrap_or(Around::Other);
            match &toks[i].t {
                T::LBrace => open.push(std::mem::replace(&mut next, Around::Brace)),
                T::LParen | T::LBracket => open.push(Around::Other),
                T::RParen | T::RBracket => {
                    open.pop();
                }
                T::RBrace => {
                    if let Some(Around::Module(m)) = open.pop() {
                        let mut places = look.modules.places.iter_mut().rev();
                        if let Some(place) = places.find(|p| p.2 == m && p.1 == u32::MAX) {
                            place.1 = toks[i].end;
                        }
                        look.is_out[i] = m != 0;
                        current = look.modules.all[m].parent.unwrap_or(0);
                    }
                }
                T::Semi => next = Around::Brace,
                T::Hash => {
                    // What an attribute names is of Rust.
                    let from = i + 1 + usize::from(toks.get(i + 1).is_some_and(|t| t.t == T::Bang));
                    if toks.get(from).is_some_and(|t| t.t == T::LBracket) {
                        let mut depth = 0;
                        let end = (from..toks.len()).find(|k| {
                            match toks[*k].t {
                                T::LBracket => depth += 1,
                                T::RBracket => depth -= 1,
                                _ => {}
                            }
                            depth == 0
                        });
                        skip_to = end.map_or(i, |end| end + 1);
                        look.is_member[i..skip_to].fill(true);
                    }
                }
                T::Fn | T::Struct | T::Enum | T::Const => {
                    look.declares(toks, i, i + 1, around, current);
                    if toks[i].t == T::Enum {
                        next = Around::Enum;
                    }
                }
                T::Ident(w) => match w.as_str() {
                    // Everything is visible everywhere.
                    "pub" => look.is_out[i..behind_visibility(toks, i)].fill(true),
                    "impl" if begins_item(toks, i) => next = Around::Type,
                    "trait" if word(toks.get(i + 1)).is_some() => {
                        look.declares(toks, i, i + 1, around, current);
                        next = Around::Type;
                    }
                    "type" if word(toks.get(i + 1)).is_some() => {
                        look.declares(toks, i, i + 1, around, current);
                    }
                    "static" => {
                        let is_mut = toks.get(i + 1).is_some_and(|t| t.t == T::Mut);
                        look.declares(toks, i, i + 1 + usize::from(is_mut), around, current);
                    }
                    "mod" if matches!(around, Around::Module(_) | Around::Brace) => {
                        let opens = toks.get(i + 2).is_some_and(|t| t.t == T::LBrace);
                        if let Some(name) = word(toks.get(i + 1)).filter(|_| opens) {
                            let is_for_tests = tests.contains(&toks[i].start);
                            let new = look.modules.enter(current, name, is_for_tests, &toks[i]);
                            look.is_out[look_back(toks, i)..i + 3].fill(true);
                            open.push(Around::Module(new));
                            current = new;
                            skip_to = i + 3;
                        }
                    }
                    "use" if matches!(around, Around::Module(_) | Around::Brace) => {
                        skip_to = look.imports(toks, i, around, current);
                    }
                    _ => look.is_member[i] |= is_member(toks, i, around),
                },
                _ => {}
            }
        }
        let is_open = |place: &&(u32, u32, usize)| place.1 == u32::MAX;
        if let Some((start, _, m)) = look.modules.places.iter().rev().find(is_open) {
            let name = look.modules.all[*m].path.join("::");
            return Err(SyntaxError {
                code: "E0002",
                msg: format!("the module `{name}` is not closed; expected `}}` before the end"),
                start: *start,
                end: *start + 3,
            });
        }
        Ok(look)
    }

    /// Notes what is declared at `at`, whose name is at `name`, unless it belongs to a type.
    fn declares(&mut self, toks: &[Token], at: usize, name: usize, around: Around, module: usize) {
        let Some(own) = word(toks.get(name)).filter(|w| !w.contains([':', '.'])) else {
            return;
        };
        if around == Around::Type {
            self.is_member[name] = true;
            return;
        }
        let ends = |t: &&Token| !matches!(t.t, T::LBrace | T::Semi | T::LParen | T::Eof);
        let head = toks[at..].iter().take_while(ends).count();
        let has_brace = toks.get(at + head).is_some_and(|t| t.t == T::LBrace);
        let known = self.modules.all[module]
            .declared
            .entry(own.to_string())
            .or_default();
        if toks[at].t == T::Enum && has_brace {
            known.variants = variants_of(toks, at + head);
        }
        let is_function = matches!(toks[at].t, T::Fn | T::Const) || is_word_at(toks, at, "static");
        known.is_type |= !is_function;
        known.is_value |= is_function || toks[at].t == T::Struct && !has_brace;
    }

    /// Reads the `use` at `at` and returns where what follows it starts.
    fn imports(&mut self, toks: &[Token], at: usize, around: Around, module: usize) -> usize {
        let mut names = Vec::new();
        let mut end = at + 1;
        imported(toks, &mut end, &[], &mut names);
        let end = (end..toks.len())
            .find(|i| matches!(toks[*i].t, T::Semi | T::Eof))
            .unwrap_or(toks.len() - 1);
        let is_of_rust = names
            .iter()
            .all(|(_, p)| p.first().is_some_and(|f| OF_RUST.contains(&f.as_str())));
        if is_of_rust {
            // These are read later, for what the library is called here.
            self.is_member[at..end].fill(true);
        } else {
            self.is_out[look_back(toks, at)..=end].fill(true);
        }
        let within = (around == Around::Brace).then(|| (at, end_of_block(toks, at)));
        let place = (toks[at].start, toks[end].end);
        let all = names.into_iter().map(|(name, path)| Import {
            name,
            path,
            within,
            at: place,
            means: None,
        });
        self.modules.all[module].imports.extend(all);
        end + 1
    }
}

/// Where what follows a `pub` or `pub(crate)` at `at` starts.
fn behind_visibility(toks: &[Token], at: usize) -> usize {
    let is_place = toks.get(at + 2).is_some_and(|t| t.t == T::In)
        || word(toks.get(at + 2)).is_some_and(|w| HERE.contains(&w));
    if toks.get(at + 1).is_none_or(|t| t.t != T::LParen) || !is_place {
        return at + 1;
    }
    let close = toks[at..].iter().position(|t| t.t == T::RParen);
    close.map_or(at + 1, |close| at + close + 1)
}

/// Whether an `impl` at `at` starts a declaration and is no type.
fn begins_item(toks: &[Token], at: usize) -> bool {
    at.checked_sub(1).is_none_or(|before| {
        matches!(
            toks[before].t,
            T::Semi | T::RBrace | T::RBracket | T::LBrace
        ) || word(toks.get(before)) == Some("unsafe")
    })
}

/// Where the declaration at `at` starts, with the `pub` before it.
fn look_back(toks: &[Token], at: usize) -> usize {
    if at > 0 && word(toks.get(at - 1)) == Some("pub") {
        return at - 1;
    }
    if at > 0 && toks[at - 1].t == T::RParen {
        let open = (0..at).rev().find(|i| toks[*i].t == T::LParen);
        if let Some(open) = open.filter(|o| *o > 0 && word(toks.get(o - 1)) == Some("pub")) {
            return open - 1;
        }
    }
    at
}

/// Whether the name at `at` is that of a part of something else.
fn is_member(toks: &[Token], at: usize, around: Around) -> bool {
    let before = at.checked_sub(1).map(|i| &toks[i].t);
    let after = |n: usize| toks.get(at + n).map(|t| &t.t);
    let follows_path = before == Some(&T::Colon) && at > 1 && toks[at - 2].t == T::Colon;
    if before == Some(&T::Dot) || follows_path {
        return true;
    }
    let is_first = matches!(before, Some(T::LBrace | T::Comma | T::RBracket | T::RParen))
        || word(at.checked_sub(1).and_then(|i| toks.get(i))) == Some("pub");
    let is_typed = after(1) == Some(&T::Colon) && after(2) != Some(&T::Colon);
    match around {
        Around::Enum => is_first,
        Around::Brace if is_first && is_typed => true,
        // `Iterator<Item = T>`, `format!("{n}", n = 3)`
        _ => matches!(before, Some(T::Lt | T::Comma)) && after(1) == Some(&T::Assign),
    }
}

/// Whether the name at `at` is that of a function: it is called, or it is `Err` that is handed on
/// like one.
fn is_called(toks: &[Token], at: usize) -> bool {
    let next = |n: usize| toks.get(at + n).map(|t| &t.t);
    let is_variant = matches!(word(toks.get(at)), Some("Some" | "Ok" | "Err"));
    let before = at.checked_sub(1).map(|i| &toks[i].t);
    next(1) == Some(&T::LParen)
        || is_variant
            && matches!(before, Some(T::LParen | T::Comma))
            && matches!(next(1), Some(T::RParen | T::Comma))
}

/// The parts of a path, and what follows them from the first `.` on.
fn split(path: &str) -> (Vec<String>, &str) {
    let end = path.find('.').unwrap_or(path.len());
    let parts = path[..end].split("::").map(str::to_string);
    (parts.collect(), &path[end..])
}

/// Where a name stands.
#[derive(Clone, Copy)]
struct Seen {
    module: usize,
    /// The token.
    at: usize,
    is_called: bool,
}

impl Modules {
    fn enter(&mut self, parent: usize, name: &str, is_for_tests: bool, at: &Token) -> usize {
        // One that is there in two parts is one module.
        let known = self.all[parent].inside.get(name).copied();
        let module = known.unwrap_or_else(|| {
            let new = self.all.len();
            let mut path = self.all[parent].path.clone();
            path.push(name.to_string());
            self.all.push(Module {
                path,
                parent: Some(parent),
                belongs_to: if is_for_tests { parent } else { new },
                ..Module::default()
            });
            self.all[parent].inside.insert(name.to_string(), new);
            new
        });
        self.places.push((at.start, u32::MAX, module));
        module
    }

    /// Tests that declare something their module has too are a module of their own.
    fn keep_apart(&mut self) {
        for m in 1..self.all.len() {
            let parent = self.all[m].belongs_to;
            let others = (0..self.all.len()).filter(|o| *o != m);
            let mut beside = others.filter(|o| self.all[*o].belongs_to == parent);
            let is_known = |other: usize| {
                let mut names = self.all[m].declared.keys();
                names.any(|name| self.all[other].declared.contains_key(name))
            };
            if parent != m && beside.any(is_known) {
                self.all[m].belongs_to = m;
            }
        }
    }

    /// The module that what stands at `offset` belongs to.
    fn at(&self, offset: u32) -> usize {
        let mut places = self.places.iter().rev();
        let place = places.find(|(from, to, _)| (*from..*to).contains(&offset));
        place.map_or(0, |(_, _, m)| self.all[*m].belongs_to)
    }

    // ---- what a name means ------------------------------------------------

    /// Whether what `own` declares can be what a name is asked for.
    fn fits(own: &Declared, asked: For) -> bool {
        match asked {
            For::More => own.is_type,
            For::Call => own.is_value,
            For::Any => true,
        }
    }

    /// What `name` is in `module`, as it is seen there and from outside.
    fn member(&self, module: usize, name: &str, asked: For, depth: usize) -> Option<Meaning> {
        let m = &self.all[module];
        let inside = m.inside.get(name).map(|k| Meaning::Module(*k));
        if asked == For::More && inside.is_some() {
            return inside;
        }
        if m.declared.get(name).is_some_and(|d| Self::fits(d, asked)) {
            return Some(Meaning::Item(module, name.to_string(), Vec::new()));
        }
        inside.or_else(|| {
            let own = m.imports.iter().filter(|i| i.within.is_none());
            self.given(own, name, asked, depth)
        })
    }

    /// What `imports` give under this name.
    fn given<'i>(
        &'i self,
        imports: impl Iterator<Item = &'i Import> + Clone,
        name: &str,
        asked: For,
        depth: usize,
    ) -> Option<Meaning> {
        let own = imports.clone().filter(|i| i.name == name);
        let mut own = own.filter_map(|i| i.means.clone()).filter(|m| match m {
            Meaning::Item(of, own, rest) if rest.is_empty() => {
                let own = self.all[*of].declared.get(own);
                own.is_none_or(|d| Self::fits(d, asked))
            }
            _ => true,
        });
        own.next().or_else(|| {
            let all = imports.filter(|i| i.name == "*" && depth < 8);
            let mut all = all.filter_map(|i| match i.means.as_ref()? {
                Meaning::Module(of) => self.member(*of, name, asked, depth + 1),
                Meaning::Item(of, own, rest) if rest.is_empty() => {
                    let variants = &self.all[*of].declared.get(own)?.variants;
                    let is_one = variants.iter().any(|v| v == name);
                    is_one.then(|| Meaning::Item(*of, own.clone(), vec![name.to_string()]))
                }
                _ => None,
            });
            all.next()
        })
    }

    /// What the first name of a path means.
    fn head(&self, seen: Seen, name: &str, asked: For) -> Option<Meaning> {
        let m = &self.all[seen.module];
        let mut blocks: Vec<&Import> = m.imports.iter().filter(|i| i.within.is_some()).collect();
        blocks.retain(|i| {
            i.within
                .is_some_and(|(from, to)| (from..to).contains(&seen.at))
        });
        // The innermost block comes first.
        blocks.sort_by_key(|i| i.within.map(|(from, to)| to - from));
        if let Some(found) = self.given(blocks.into_iter(), name, asked, 0) {
            return Some(found);
        }
        let found = self.member(seen.module, name, asked, 0);
        found.or_else(|| {
            // In a program in Graft what the modules around this one have is seen as well.
            let around = std::iter::successors(m.parent, |outer| self.all[*outer].parent);
            let mut around = around.filter(|_| !ALWAYS.contains(&name));
            around.find_map(|outer| self.member(outer, name, asked, 0))
        })
    }

    /// The module around `module`.
    fn up(&self, module: usize) -> Meaning {
        match (self.all[module].parent, self.file.split_last()) {
            (Some(parent), _) => Meaning::Module(parent),
            (None, Some((_, outer))) => Meaning::Outside(outer.to_vec()),
            (None, None) => Meaning::Module(module),
        }
    }

    /// Goes on from `from` to what `name` is there.
    fn step(&self, from: Meaning, name: &str, asked: For) -> Option<Meaning> {
        Some(match from {
            Meaning::Module(m) => match name {
                "self" => Meaning::Module(m),
                "super" => self.up(m),
                _ => self.member(m, name, asked, 0)?,
            },
            Meaning::Item(m, own, mut rest) => {
                rest.push(name.to_string());
                Meaning::Item(m, own, rest)
            }
            Meaning::OfRust(mut path) => {
                path.push(name.to_string());
                Meaning::OfRust(path)
            }
            Meaning::Outside(mut path) => {
                match name {
                    "super" => {
                        path.pop();
                    }
                    "self" => {}
                    _ => path.push(name.to_string()),
                }
                self.outside(path)
            }
        })
    }

    fn outside(&self, path: Vec<String>) -> Meaning {
        match path == self.file {
            true => Meaning::Module(0),
            false => Meaning::Outside(path),
        }
    }

    /// What a path means, if it leads to something in this file or starts with a word such as
    /// `super`.
    fn resolve(&self, seen: Seen, path: &[String]) -> Option<Meaning> {
        let first = path.first()?;
        let last = if seen.is_called { For::Call } else { For::Any };
        let asked = |at: usize| if at < path.len() { For::More } else { last };
        let of_file =
            !self.file.is_empty() && path.len() > self.file.len() && path.starts_with(&self.file);
        let (mut found, mut at) = match first.as_str() {
            "self" => (Meaning::Module(seen.module), 1),
            "super" => (self.up(seen.module), 1),
            "crate" => (self.outside(Vec::new()), 1),
            _ => match self.head(seen, first, asked(1)) {
                Some(found) => (found, 1),
                None if of_file => (Meaning::Module(0), self.file.len()),
                None => return None,
            },
        };
        while let Some(name) = path.get(at) {
            let here = found.clone();
            at += 1;
            found = match self.step(found, name, asked(at)) {
                Some(found) => found,
                // A file beside this one can have it.
                None => {
                    let Meaning::Module(m) = here else {
                        return None;
                    };
                    let whole = self.file.iter().chain(&self.all[m].path);
                    let whole = whole.chain(&path[at - 1..]).cloned();
                    return Some(Meaning::Outside(whole.collect()));
                }
            };
        }
        Some(found)
    }

    /// Finds out what every `use` stands for. One can go through others.
    fn read_imports(&mut self) -> Vec<SyntaxError> {
        for m in &mut self.all {
            for i in &mut m.imports {
                if i.path
                    .first()
                    .is_some_and(|f| OF_RUST.contains(&f.as_str()))
                {
                    i.means = Some(Meaning::OfRust(i.path.clone()));
                }
            }
        }
        for is_last in [false, false, false, false, false, true] {
            let mut found = Vec::new();
            for (module, m) in self.all.iter().enumerate() {
                for (k, i) in m.imports.iter().enumerate() {
                    if i.means.is_some() {
                        continue;
                    }
                    let seen = Seen {
                        module,
                        at: i.within.map_or(usize::MAX, |(from, _)| from),
                        is_called: false,
                    };
                    let means = self.resolve(seen, &i.path);
                    // What is not known yet can come from a `use` that was not read yet.
                    let is_open = matches!(means, None | Some(Meaning::Outside(_))) && !is_last;
                    let means = means.or_else(|| Some(Meaning::Outside(i.path.clone())));
                    if !is_open {
                        found.push((module, k, means));
                    }
                }
            }
            for (module, k, means) in found {
                self.all[module].imports[k].means = means;
            }
        }
        let globs = self.all.iter().flat_map(|m| &m.imports);
        let globs = globs.filter(|i| i.name == "*");
        // What is around this file is seen from it.
        let is_other = |path: &[String]| !self.file.starts_with(path);
        globs
            .filter(|i| matches!(&i.means, Some(Meaning::Outside(path)) if is_other(path)))
            .map(|i| SyntaxError {
                code: "E0002",
                msg: "there is no `use ..::*` for what is in another file; write the names, or `module::name` where one is used".to_string(),
                start: i.at.0,
                end: i.at.1,
            })
            .collect()
    }

    // ---- marks ------------------------------------------------------------

    /// A name of the file with the mark of its module.
    fn marked(&self, module: usize, name: &str) -> String {
        let of = self.all[module].belongs_to;
        // The function a program starts with is looked for by its name.
        match of == 0 && name == "main" {
            true => name.to_string(),
            false => format!("{name}{}{of}{END}", self.mark),
        }
    }

    /// The path into another file as it is written here.
    fn written_outside(&self, path: &[String]) -> String {
        let first = path.first().map_or("", String::as_str);
        let is_known = |m: &Module| m.inside.contains_key(first) || m.declared.contains_key(first);
        let is_always = path.len() == 1 && !self.file.is_empty() && ALWAYS.contains(&first);
        // What the modules around the file have is seen first, and is not known here.
        let is_hidden = is_always || self.file.len() > 1 && self.file[0] != first;
        // What is at the root of the program is what a path from there means.
        let own = usize::from(self.file.is_empty());
        match self.all[own..].iter().any(is_known) || is_hidden {
            true => format!("crate::{}", path.join("::")),
            false => path.join("::"),
        }
    }

    /// How a path is written while the file is read; none if it stays as it is.
    fn rewritten(&self, seen: Seen, path: &str) -> Option<String> {
        let (parts, after) = split(path);
        let name = parts.last()?;
        let text = match self.resolve(seen, &parts)? {
            Meaning::Module(_) => return None,
            Meaning::Item(m, own, rest) => {
                let mut text = self.marked(m, &own);
                for part in rest {
                    text = format!("{text}::{part}");
                }
                text
            }
            Meaning::Outside(path) => self.written_outside(&path),
            // The library is meant, although the program has this name too.
            Meaning::OfRust(path) => {
                let is_own = |m: &Module| m.declared.contains_key(name.as_str());
                let is_often = !self.file.is_empty() && OFTEN_OWN.contains(&name.as_str());
                let can_be_own = is_often || self.all.iter().any(is_own);
                if parts.len() > 1 || path.last() != Some(name) || !can_be_own {
                    return None;
                }
                path.join("::")
            }
        };
        Some(text + after)
    }

    /// The text of a literal with the names in its `{..}` as `rewritten` has them.
    fn in_text(&self, text: &str, seen: Seen, is_other: &dyn Fn(&str) -> bool) -> Option<String> {
        let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let mut out = String::with_capacity(text.len());
        let mut changed = false;
        // Depth of braces, and whether the hole is past its `:` or inside of a string.
        let (mut depth, mut spec, mut quoted) = (0usize, false, false);
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let starts = (c.is_ascii_alphabetic() || c == '_') && !out.ends_with(is_part);
            if depth > 0 && !quoted && starts {
                let mut end = 0;
                loop {
                    end += rest[end..].chars().take_while(|c| is_part(*c)).count();
                    let next = |n: usize| rest[end + n..].starts_with(|c: char| is_part(c));
                    match rest[end..].starts_with("::") && next(2) {
                        true => end += 2,
                        false if rest[end..].starts_with('.') && next(1) && !spec => end += 1,
                        false => break,
                    }
                }
                let (path, after) = rest.split_at(end);
                rest = after;
                let is_path = !out.ends_with('.') && !out.ends_with("::");
                let is_meant = !spec || after.starts_with('$');
                let is_called = after.starts_with('(');
                let own = path.split(['.', ':']).next().unwrap_or(path);
                let is_hidden = !path.contains("::") && !is_called && is_other(own);
                let seen = Seen { is_called, ..seen };
                match self
                    .rewritten(seen, path)
                    .filter(|_| is_path && is_meant && !is_hidden)
                {
                    Some(new) => {
                        changed = true;
                        out.push_str(&new);
                    }
                    None => out.push_str(path),
                }
                continue;
            }
            out.push(c);
            rest = &rest[c.len_utf8()..];
            match c {
                '"' if depth > 0 => quoted = !quoted,
                '{' | '}' if depth == 0 && rest.starts_with(c) => {
                    out.push(c);
                    rest = &rest[1..];
                }
                '{' if !quoted => depth += 1,
                '}' if !quoted => {
                    depth = depth.saturating_sub(1);
                    spec = false;
                }
                ':' if depth > 0 && !quoted => match rest.starts_with(':') {
                    true => {
                        out.push(':');
                        rest = &rest[1..];
                    }
                    false => spec = true,
                },
                _ => {}
            }
        }
        changed.then_some(out)
    }

    /// `text` with the names in it as they are written in `module`.
    fn unmarked(&self, text: &str, module: usize) -> String {
        let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some((at, ..)) = next_mark(rest, self.mark) {
            // The names of the language are of ASCII.
            let own = rest[..at]
                .bytes()
                .rev()
                .take_while(|b| is_part(char::from(*b)));
            let from = at - own.count();
            out.push_str(&rest[..from]);
            // A name can be made of others, each with its mark.
            let end = rest[from..]
                .find(|c| !is_part(c))
                .map_or(rest.len(), |i| from + i);
            let (whole, mut after) = (&rest[from..end], &rest[from..end]);
            let mut of = None;
            while let Some((_, end, k)) = next_mark(after, self.mark) {
                after = &after[end..];
                of = Some(k);
            }
            let name = plain(whole);
            match of.filter(|k| after.is_empty() && self.has(*k, &name)) {
                Some(k) => out.push_str(&self.seen_from(module, k, &name)),
                None => out.push_str(&name),
            }
            rest = &rest[end..];
        }
        out.push_str(rest);
        out
    }

    /// Whether something in `module` is called so.
    fn has(&self, module: usize, name: &str) -> bool {
        let mut parts = self.all.iter().filter(|m| m.belongs_to == module);
        parts.any(|m| m.declared.contains_key(name))
    }

    /// How the item `name` of the module `of` is written in `module`.
    fn seen_from(&self, module: usize, of: usize, name: &str) -> String {
        let here = &self.all[module].path;
        let there = &self.all[of].path;
        if module == of {
            return name.to_string();
        }
        let is_inside = there.starts_with(here);
        let mut path: Vec<&str> = match is_inside {
            true => Vec::new(),
            false => self.file.iter().map(String::as_str).collect(),
        };
        let skip = if is_inside { here.len() } else { 0 };
        path.extend(there[skip..].iter().map(String::as_str));
        path.push(name);
        let first = path[0];
        // What is called so in this module or one around it, or everywhere, is seen first.
        let around = std::iter::successors(Some(module), |m| self.all[*m].parent);
        let mut around = around.filter(|m| *m != 0 || !self.file.is_empty());
        let is_hidden = !is_inside
            && (around.any(|m| self.has(m, first) || self.all[m].inside.contains_key(first))
                || path.len() == 1 && ALWAYS.contains(&first));
        match is_hidden {
            true => format!("crate::{}", path.join("::")),
            false => path.join("::"),
        }
    }

    fn unmark_type(&self, ty: Ty, module: usize) -> Ty {
        ty.map(&mut |t| match t {
            Ty::Named(name, args) if name.contains(self.mark) => {
                let args: Vec<Ty> = args.iter().map(|a| self.unmark_type(*a, module)).collect();
                Some(Ty::Named(
                    intern(&self.unmarked(name, module)),
                    Ty::leak_all(&args),
                ))
            }
            Ty::Dyn(name, args) if name.contains(self.mark) => {
                let args: Vec<Ty> = args.iter().map(|a| self.unmark_type(*a, module)).collect();
                Some(Ty::Dyn(
                    intern(&self.unmarked(name, module)),
                    Ty::leak_all(&args),
                ))
            }
            _ => None,
        })
    }

    fn unmark(&self, n: &mut Node, module: usize) {
        if n.val.contains(self.mark) {
            n.val = match n.kind {
                // The name of a field, which was written like that of a function.
                Kind::FieldInit | Kind::Field | Kind::TypeParam => plain(&n.val),
                _ => self.unmarked(&n.val, module),
            };
        }
        if let Some(ty) = n.ty.get() {
            n.ty.set(self.unmark_type(ty, module));
        }
        for k in &mut n.kids {
            self.unmark(k, module);
        }
    }

    /// Takes the marks off an item that was read at `offset`, which gets its name in the file.
    pub(super) fn place(&self, mut item: Node, offset: u32) -> Node {
        let mut module = self.at(offset);
        // What belongs to a type of the file stands beside that type.
        let owner = item.val.rsplit_once("::").map(|(owner, _)| owner);
        if let Some(of) = owner.and_then(|o| self.module_of_mark(o)) {
            module = of;
        }
        self.unmark(&mut item, module);
        let path = &self.all[module].path;
        if !path.is_empty() {
            item.val = format!("{}::{}", path.join("::"), item.val);
        }
        item
    }

    /// The module that a name with a mark at its end is of.
    fn module_of_mark(&self, name: &str) -> Option<usize> {
        let (_, end, of) = next_mark(name, self.mark)?;
        (end == name.len() && !name.contains(['<', ':'])).then_some(of)
    }

    /// An error says the names as the program has them.
    pub(super) fn unmark_error(&self, e: &mut SyntaxError) {
        if e.msg.contains(self.mark) {
            e.msg = self.unmarked(&e.msg, self.at(e.start));
        }
    }
}

/// The modules inside of a text of the file `file`: where each starts and ends and where its name
/// stands, with its full name. None if it has none.
pub(crate) fn modules_in(src: &str, file: &str) -> Vec<(u32, u32, u32, String)> {
    if !src.contains("mod ") {
        return Vec::new();
    }
    let toks = crate::lexer::lex_all(src, &mut Vec::new());
    let Ok(look) = Look::at(&toks, file, &[], MARKS[0]) else {
        return Vec::new();
    };
    let whole = |m: usize| {
        let parts = look.modules.file.iter().chain(&look.modules.all[m].path);
        parts.map(String::as_str).collect::<Vec<_>>().join("::")
    };
    let name_at = |from: u32| {
        let word = toks.iter().position(|t| t.start == from);
        word.and_then(|i| toks.get(i + 1)).map_or(from, |t| t.start)
    };
    let places = look.modules.places.iter();
    places
        .map(|&(from, to, m)| (from, to, name_at(from), whole(m)))
        .collect()
}

/// The next mark in `text`: where it starts and ends, and its number.
fn next_mark(text: &str, mark: &str) -> Option<(usize, usize, usize)> {
    let mut from = 0;
    while let Some(at) = text[from..].find(mark).map(|i| from + i) {
        let number = at + mark.len();
        let digits = text[number..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        let end = number + digits;
        if digits > 0 && text[end..].starts_with(END) {
            let of = text[number..end].parse().ok()?;
            return Some((at, end + END.len(), of));
        }
        from = number;
    }
    None
}

/// The name without the marks in it.
pub(super) fn plain(name: &str) -> String {
    let mut out = name.to_string();
    for mark in MARKS {
        while let Some((from, to, _)) = next_mark(&out, mark) {
            out.replace_range(from..to, "");
        }
    }
    out
}
/// Takes the modules in a file apart: the names in the tokens get their marks, and what says a
/// module or an import is left out. `file` is the module the file is, `tests` the places of
/// the modules for tests.
pub(super) fn flatten(
    toks: &mut Vec<Token>,
    file: &str,
    tests: &[u32],
) -> Result<Modules, Vec<SyntaxError>> {
    let has = |mark: &str| {
        toks.iter().any(|t| match &t.t {
            T::Ident(w) | T::Str(w) => w.contains(mark),
            _ => false,
        })
    };
    let mark = MARKS.into_iter().find(|m| !has(m)).unwrap_or(MARKS[0]);
    let Look {
        mut modules,
        module,
        is_member,
        is_out,
    } = Look::at(toks, file, tests, mark).map_err(|e| vec![e])?;
    modules.keep_apart();
    let errors = modules.read_imports();
    if !errors.is_empty() {
        return Err(errors);
    }
    // Only a function can be called like a variable.
    let functions: HashSet<&str> = modules
        .all
        .iter()
        .flat_map(|m| m.declared.keys())
        .map(String::as_str)
        .filter(|n| n.starts_with(|c: char| c.is_ascii_lowercase() || c == '_'))
        .collect();
    let locals = Locals::find(toks, &functions);
    let mut written: Vec<(usize, T)> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        if is_out[i] || is_member[i] {
            continue;
        }
        let seen = Seen {
            module: module[i],
            at: i,
            is_called: is_called(toks, i),
        };
        match &t.t {
            T::Ident(path) => {
                let own = path.split('.').next().unwrap_or(path);
                if locals.has(own, i) {
                    continue;
                }
                written.extend(modules.rewritten(seen, path).map(|p| (i, T::Ident(p))));
            }
            T::Str(text) if text.contains('{') => {
                let is_other = |name: &str| {
                    locals.has(name, i) || super::locals::is_named_after(toks, i, name)
                };
                let new = modules.in_text(text, seen, &is_other);
                written.extend(new.map(|t| (i, T::Str(t))));
            }
            _ => {}
        }
    }
    for (i, t) in written {
        toks[i].t = t;
    }
    super::modules::leave_out(toks, &is_out);
    Ok(modules)
}
