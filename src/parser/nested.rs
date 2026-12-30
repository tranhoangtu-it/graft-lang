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
use std::sync::Arc;

use crate::lexer::{SyntaxError, Token, T};

use super::far_names::FarNames;
use super::locals::Locals;
use super::marks::MARKS;

/// What a path to something in the same program can start with.
const HERE: [&str; 3] = ["self", "super", "crate"];

/// The libraries of Rust.
const OF_RUST: [&str; 3] = ["std", "core", "alloc"];

/// Names that Rust knows everywhere, so that one of the program is meant only where it was
/// declared or imported.
pub(super) const ALWAYS: [&str; 16] = [
    "Option", "Some", "None", "Result", "Ok", "Err", "Vec", "String", "Box", "Drop", "drop",
    "Iterator", "ToString", "Clone", "Default", "Into",
];

/// Functions of Rust's library that programs often have as well. Another file can have one, which
/// is seen from a module.
pub(super) const OFTEN_OWN: [&str; 4] = ["max", "min", "replace", "take"];

/// Words that are no names, although the lexer gives them as such.
const WORDS: [&str; 17] = [
    "as", "async", "await", "dyn", "extern", "impl", "loop", "mod", "move", "pub", "ref", "self",
    "static", "trait", "type", "unsafe", "where",
];

/// What a file declares under a name.
#[derive(Default, Clone)]
pub(super) struct Declared {
    /// Those of an enum.
    pub(super) variants: Vec<String>,
    /// A path can go on from it, as from a type.
    pub(super) is_type: bool,
    /// It can be called or is a value: a function or a struct without names for its fields.
    pub(super) is_value: bool,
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
pub(super) struct Import {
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
pub(super) struct Module {
    /// The names on the way to it from the root of the file.
    pub(super) path: Vec<String>,
    pub(super) parent: Option<usize>,
    pub(super) declared: HashMap<String, Declared>,
    pub(super) inside: HashMap<String, usize>,
    pub(super) imports: Vec<Import>,
    /// The module that what it declares belongs to: tests stand beside what they test.
    pub(super) belongs_to: usize,
}

/// What a path stands for.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Meaning {
    /// Something the file declares, and what follows its name in the path.
    Item(usize, String, Vec<String>),
    Module(usize),
    /// A path from the root of the program into another file.
    Outside(Vec<String>),
    OfRust(Vec<String>),
}

/// The modules in a file. The first is the file itself.
pub(super) struct Modules {
    pub(super) all: Vec<Module>,
    /// Where the text of each starts and ends, in their order. One can be there in parts.
    pub(super) places: Vec<(u32, u32, usize)>,
    pub(super) mark: &'static str,
    /// The module the file is, by its parts.
    pub(super) file: Vec<String>,
    /// What the other files of the project have, if there is a need to know it.
    pub(super) others: Arc<FarNames>,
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
                others: Arc::default(),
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
pub(super) fn split(path: &str) -> (Vec<String>, &str) {
    let end = path.find('.').unwrap_or(path.len());
    let parts = path[..end].split("::").map(str::to_string);
    (parts.collect(), &path[end..])
}

/// Where a name stands.
#[derive(Clone, Copy)]
pub(super) struct Seen {
    pub(super) module: usize,
    /// The token.
    pub(super) at: usize,
    pub(super) is_called: bool,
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
    pub(super) fn at(&self, offset: u32) -> usize {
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
                Meaning::Outside(path) if !self.others.is_empty() => {
                    let whole = [path.as_slice(), &[name.to_string()]].concat();
                    let is_module = asked == For::More && self.others.has_module(&whole);
                    let found = is_module.then(|| whole.clone());
                    found
                        .or_else(|| self.others.find(&whole))
                        .map(Meaning::Outside)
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
    pub(super) fn resolve(&self, seen: Seen, path: &[String]) -> Option<Meaning> {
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
                None => return self.in_other_file(path),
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

    /// A path that starts with the module of another file.
    fn in_other_file(&self, path: &[String]) -> Option<Meaning> {
        if self.others.is_empty() || path.len() < 2 {
            return None;
        }
        // The file can have modules below it.
        let mut bases = [self.file.as_slice(), &[]].into_iter();
        bases.find_map(|base| {
            let is_module = self.others.has_module(&[base, &path[..1]].concat());
            is_module.then(|| Meaning::Outside([base, path].concat()))
        })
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
        let is_other =
            |path: &[String]| !self.file.starts_with(path) && !self.others.has_all_of(path);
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

/// What one module of a file has for others.
pub(super) struct Exported {
    /// Its full name.
    pub(super) module: String,
    /// What it declares, with the variants of an enum.
    pub(super) own: HashMap<String, Vec<String>>,
    /// The names it gets by `use`, with their paths.
    pub(super) passed_on: Vec<(String, Vec<String>)>,
}

/// What the modules of a text have, which is the file `file`.
pub(super) fn exported(src: &str, file: &str) -> Vec<Exported> {
    let toks = crate::lexer::lex_all(src, &mut Vec::new());
    let Ok(look) = Look::at(&toks, file, &[], MARKS[0]) else {
        return Vec::new();
    };
    let Modules { all, file, .. } = look.modules;
    let modules = all.into_iter().map(|m| {
        let of_rust = |i: &Import| {
            i.path
                .first()
                .is_some_and(|f| OF_RUST.contains(&f.as_str()))
        };
        let imports = m.imports.into_iter();
        let imports = imports.filter(|i| i.within.is_none() && !of_rust(i));
        Exported {
            module: [file.as_slice(), &m.path].concat().join("::"),
            own: m
                .declared
                .into_iter()
                .map(|(n, d)| (n, d.variants))
                .collect(),
            passed_on: imports.map(|i| (i.name, i.path)).collect(),
        }
    });
    modules.collect()
}

/// Takes the modules in a file apart: the names in the tokens get their marks, and what says a
/// module or an import is left out. `file` is the module the file is, `tests` the places of
/// the modules for tests.
pub(super) fn flatten(
    toks: &mut Vec<Token>,
    file: &str,
    tests: &[u32],
    others: &Arc<FarNames>,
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
    modules.others = Arc::clone(others);
    modules.keep_apart();
    let errors = modules.read_imports();
    if !errors.is_empty() {
        return Err(errors);
    }
    // Only a function can be called like a variable, one of this file or one that a `use` brings.
    let own = modules.all.iter().flat_map(|m| m.declared.keys());
    let brought = modules.all.iter().flat_map(|m| &m.imports);
    let functions: HashSet<&str> = own
        .chain(brought.map(|i| &i.name))
        .chain(others.names())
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
                if locals.has(own, i) || WORDS.contains(&own) {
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
