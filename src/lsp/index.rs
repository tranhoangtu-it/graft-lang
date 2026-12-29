//! Every name of a project with what it stands for: where each variable, function, type,
//! field and variant is declared and used. The tree says what there is, the checker notes
//! say what a name refers to, and the tokens say where exactly it is written.

use crate::ast::{binding, is_known_variant, members, type_params, Kind, Node};
use crate::defs::{is_builtin, module_of, own_part, Signatures};
use crate::lexer::{lex_all, T};
use crate::names;
use crate::types::{is_tuple, Ty};

use super::workspace::Proj;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A variable or a type parameter, by the file and the offset of its declaration.
    Local(u32, u32),
    /// A function, a type or a constant, by its full name.
    Item(String),
    /// A field or a variant, by the full name of what it is part of.
    Member(String, String),
    Module(String),
    Builtin(String),
}

/// `P { x }` says the field and the variable with one word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Short {
    No,
    Field,
    Variable,
}

#[derive(Clone, Debug)]
pub struct Occurrence {
    pub file: u32,
    pub start: u32,
    pub end: u32,
    pub key: Key,
    pub is_declaration: bool,
    pub short: Short,
}

#[derive(Clone, Debug)]
pub struct Local {
    pub name: String,
    pub ty: Option<Ty>,
    pub mutable: bool,
    /// `let`, a parameter, a type parameter.
    pub is_param: bool,
    pub is_type: bool,
    pub file: u32,
    pub at: u32,
    /// Where the name can be used.
    pub from: u32,
    pub to: u32,
}

#[derive(Default)]
pub struct Index {
    /// In the order of the files and the text.
    pub occurrences: Vec<Occurrence>,
    pub locals: Vec<Local>,
}

impl Index {
    pub fn of(proj: &Proj) -> Index {
        let mut index = Index::default();
        for file in 0..proj.units.len() {
            let text = proj.text(file);
            let words = words(text);
            let mut walker = Walker {
                text,
                taken: vec![false; words.len()],
                words,
                file: file as u32,
                module: "",
                sigs: &proj.sigs,
                scope: Vec::new(),
                type_names: Vec::new(),
                until: 0,
                out: &mut index,
            };
            let module = proj.code.files.get(file).map_or("", |f| &f.module);
            for item in proj.items_of(file) {
                walker.item(item);
            }
            walker.heads(module);
        }
        index.occurrences.sort_by_key(|o| (o.file, o.start));
        index
    }

    /// The names of one item of a file, read from a text that need not be the file's.
    pub fn of_item(proj: &Proj, file: usize, text: &str, item: &Node) -> Index {
        let mut index = Index::default();
        let words = words(text);
        let mut walker = Walker {
            text,
            taken: vec![false; words.len()],
            words,
            file: file as u32,
            module: "",
            sigs: &proj.sigs,
            scope: Vec::new(),
            type_names: Vec::new(),
            until: 0,
            out: &mut index,
        };
        walker.item(item);
        index
    }

    /// The occurrence at an offset; the variable of `P { x }`, not the field.
    pub fn at(&self, file: usize, offset: usize) -> Option<&Occurrence> {
        let (file, offset) = (file as u32, offset as u32);
        let here = |o: &&Occurrence| o.file == file && o.start <= offset && offset <= o.end;
        let first = self
            .occurrences
            .partition_point(|o| (o.file, o.end) < (file, offset));
        let around = self.occurrences.get(first..).unwrap_or_default();
        let found = around
            .iter()
            .take_while(|o| o.file == file && o.start <= offset)
            .filter(here);
        found.max_by_key(|o| (offset < o.end, o.short == Short::Variable, o.start))
    }

    pub fn local(&self, key: &Key) -> Option<&Local> {
        let Key::Local(file, at) = key else {
            return None;
        };
        let found = self
            .locals
            .binary_search_by_key(&(*file, *at), |l| (l.file, l.at));
        match found {
            Ok(i) => self.locals.get(i),
            Err(_) => self.locals.iter().find(|l| l.file == *file && l.at == *at),
        }
    }

    pub fn of_key<'a>(&'a self, key: &'a Key) -> impl Iterator<Item = &'a Occurrence> + 'a {
        self.occurrences.iter().filter(move |o| o.key == *key)
    }
}

/// The names written in a text, with their places. `a.b` and `m::f` are one token and two
/// words, and the values inside of a string such as `"{a + b}"` count as well.
pub fn words(text: &str) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    words_from(text, 0, 2, &mut out);
    out.sort_unstable();
    out
}

fn words_from(text: &str, offset: u32, depth: u32, out: &mut Vec<(u32, u32)>) {
    let mut errors = Vec::new();
    for token in lex_all(text, &mut errors) {
        let source = text.get(token.start as usize..token.end as usize);
        let Some(source) = source else { continue };
        let at = offset + token.start;
        match token.t {
            T::Ident(_) => {
                let mut start = 0;
                for part in source.split(['.', ':']) {
                    if !part.is_empty() {
                        let from = at + start as u32;
                        out.push((from, from + part.len() as u32));
                    }
                    start += part.len() + 1;
                }
            }
            T::Str(_) if depth > 0 && source.contains('{') => {
                for (from, to) in holes(source) {
                    let inside = source.get(from..to).unwrap_or_default();
                    words_from(inside, at + from as u32, depth - 1, out);
                }
            }
            _ => {}
        }
    }
}

/// What stands between `{` and `}` in the source of a string.
fn holes(source: &str) -> Vec<(usize, usize)> {
    let b = source.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    let mut open: Option<usize> = None;
    let mut depth = 0;
    while i < b.len() {
        match (b[i], open) {
            (b'\\', None) => i += 1,
            (b'{', None) if b.get(i + 1) == Some(&b'{') => i += 1,
            (b'{', None) => open = Some(i + 1),
            (b'{', Some(_)) => depth += 1,
            (b'}', Some(_)) if depth > 0 => depth -= 1,
            (b'}', Some(from)) => {
                found.push((from, i));
                open = None;
            }
            _ => {}
        }
        i += 1;
    }
    found
}

/// The struct type a value of this type is looked into as.
fn named(ty: Option<Ty>) -> Option<(&'static str, &'static [Ty])> {
    match ty?.target() {
        Ty::Named(name, args) => Some((name, args)),
        _ => None,
    }
}

fn target_of(n: &Node) -> Option<&'static str> {
    match n.target.get() {
        Some(Ty::Named(name, _)) if !name.is_empty() => Some(name),
        _ => None,
    }
}

/// The type of the variable `name` of `for first, second in ..` over a value of type `over`.
fn loop_type(over: Ty, first: Option<&str>, second: &str, name: &str) -> Option<Ty> {
    let pair = match over {
        Ty::Named("map" | "BTreeMap", [key, value]) => Some((*key, *value)),
        _ => None,
    };
    let element = over.element().or_else(|| over.items());
    let (written, ty) = match first {
        Some(first) if names::all(first).any(|n| n == name) => {
            (first, Some(pair.map_or(Ty::I64, |p| p.0)))
        }
        Some(_) => (second, pair.map(|p| p.1).or(element)),
        None => (second, element),
    };
    match names::parts(written) {
        None => ty,
        Some(parts) => {
            let at = parts.iter().position(|p| names::variable(p).0 == name)?;
            ty?.target().tuple_parts()?.get(at).copied()
        }
    }
}

struct Walker<'a> {
    text: &'a str,
    words: Vec<(u32, u32)>,
    taken: Vec<bool>,
    file: u32,
    module: &'a str,
    sigs: &'a Signatures,
    /// The variables that can be used here: their names and places in `out.locals`.
    scope: Vec<(&'a str, usize)>,
    type_names: Vec<(&'a str, Key)>,
    /// Where the block ends that is being read.
    until: u32,
    out: &'a mut Index,
}

impl<'a> Walker<'a> {
    fn word(&self, at: (u32, u32)) -> &'a str {
        self.text
            .get(at.0 as usize..at.1 as usize)
            .unwrap_or_default()
    }

    /// The first word `name` between `from` and `to` that nothing stands for yet.
    fn claim(&mut self, name: &str, from: u32, to: u32) -> Option<(u32, u32)> {
        let first = self.words.partition_point(|w| w.0 < from);
        for i in first..self.words.len() {
            let at = self.words[i];
            if at.0 >= to {
                break;
            }
            if !self.taken[i] && at.1 <= to && self.word(at) == name {
                self.taken[i] = true;
                return Some(at);
            }
        }
        None
    }

    fn push(&mut self, at: (u32, u32), key: Key, is_declaration: bool, short: Short) {
        self.out.occurrences.push(Occurrence {
            file: self.file,
            start: at.0,
            end: at.1,
            key,
            is_declaration,
            short,
        });
    }

    fn declare(&mut self, name: &'a str, at: (u32, u32), local: Local, short: Short) {
        let key = Key::Local(self.file, at.0);
        self.push(at, key, true, short);
        self.scope.push((name, self.out.locals.len()));
        self.out.locals.push(local);
    }

    fn new_local(&self, name: &str, at: (u32, u32), ty: Option<Ty>, from: u32) -> Local {
        Local {
            name: name.to_string(),
            ty: ty.filter(|t| !t.is_open()),
            mutable: false,
            is_param: false,
            is_type: false,
            file: self.file,
            at: at.0,
            from,
            to: self.until,
        }
    }

    fn lookup(&self, name: &str) -> Option<usize> {
        let found = self.scope.iter().rev().find(|(n, _)| *n == name);
        found.map(|(_, i)| *i)
    }

    fn key_of_local(&self, local: usize) -> Key {
        let at = self.out.locals.get(local).map_or(0, |l| l.at);
        Key::Local(self.file, at)
    }

    /// What a full name stands for.
    fn key_of(&self, full: &str) -> Key {
        if let Some((_, owner, at)) = self.sigs.variant(full) {
            let name = full.rsplit_once("::").map_or(full, |(_, v)| v);
            let _ = at;
            // `struct Name(A, B)` is an enum with one variant of its own name.
            return match owner.rsplit("::").next() == Some(name) {
                true => Key::Item(owner.to_string()),
                false => Key::Member(owner.to_string(), name.to_string()),
            };
        }
        if is_builtin(full) && self.sigs.function(full).is_none() {
            return Key::Builtin(full.to_string());
        }
        Key::Item(full.to_string())
    }

    /// The words of a path as it is written, which may be shorter than the full name.
    fn path(&mut self, written: &str, full: &str, from: u32, to: u32) {
        let parts: Vec<&str> = written.split("::").collect();
        let whole: Vec<&str> = full.split("::").collect();
        for (j, part) in parts.iter().enumerate() {
            let Some(at) = self.claim(part, from, to) else {
                continue;
            };
            let Some(i) = (whole.len() + j).checked_sub(parts.len()) else {
                continue;
            };
            let prefix = whole.get(..=i).unwrap_or_default().join("::");
            let key = match j + 1 == parts.len() {
                true => self.key_of(&prefix),
                false if self.sigs.type_def(&prefix).is_some() => Key::Item(prefix),
                false => Key::Module(prefix),
            };
            self.push(at, key, false, Short::No);
        }
    }

    /// The type of the field `name` of a value of type `ty`, after noting the word.
    fn field(&mut self, ty: Option<Ty>, name: &str, from: u32, to: u32) -> Option<Ty> {
        let at = self.claim(name, from, to);
        let (owner, args) = named(ty)?;
        let def = self.sigs.type_def(owner).filter(|d| !d.is_enum)?;
        let member = def.position(name)?;
        if !is_tuple(owner) {
            if let Some(at) = at {
                let key = Key::Member(owner.to_string(), name.to_string());
                self.push(at, key, false, Short::No);
            }
        }
        def.types_inside(member, args).get(member).copied()
    }

    /// A variable, a constant or a function as a value, with the fields after it.
    fn value(&mut self, path: &str, n: &Node) {
        let (from, to) = (n.span.start, n.span.end);
        let mut parts = path.split('.');
        let head = parts.next().unwrap_or_default();
        let fields: Vec<&str> = parts.collect();
        let own =
            n.ty.get()
                .filter(|_| fields.is_empty() && n.kind == Kind::Var);
        let mut ty = None;
        if let Some(local) = self.lookup(head) {
            if let Some(at) = self.claim(head, from, to) {
                let key = self.key_of_local(local);
                self.push(at, key, false, Short::No);
            }
            if let Some(local) = self.out.locals.get_mut(local) {
                local.ty = local.ty.or(own.filter(|t| !t.is_open()));
                ty = local.ty;
            }
        } else {
            let found = target_of(n).map(str::to_string).or_else(|| {
                let constant = self.sigs.find_constant(head, self.module);
                let function = || self.sigs.find_function(head, self.module).map(|(f, _)| f);
                constant.map(|(f, _)| f).or_else(function)
            });
            if let Some(full) = found {
                ty = self.sigs.constant(&full).map(|c| c.ty);
                self.path(head, &full, from, to);
            }
        }
        for f in fields {
            ty = self.field(ty, f, from, to);
        }
    }

    /// The names of types in what is written between `from` and `to`.
    fn types(&mut self, from: u32, to: u32) {
        let mut i = self.words.partition_point(|w| w.0 < from);
        while i < self.words.len() {
            let first = self.words[i];
            if first.0 >= to {
                break;
            }
            // `json::Value` is looked up as a whole.
            let mut last = i;
            while self.words.get(last + 1).is_some_and(|next| {
                next.1 <= to
                    && self.text.get(self.words[last].1 as usize..next.0 as usize) == Some("::")
            }) {
                last += 1;
            }
            let written = self.word((first.0, self.words[last].1));
            let generic = self.type_names.iter().find(|(n, _)| *n == written);
            if let Some((_, key)) = generic {
                let key = key.clone();
                if let Some(at) = self.claim(written, first.0, first.1) {
                    self.push(at, key, false, Short::No);
                }
            } else if let Some(full) = self.sigs.find_type(written, self.module) {
                if !crate::types::BUILTIN_TYPES.contains(&full) {
                    self.path(written, full, first.0, self.words[last].1);
                }
            }
            i = last + 1;
        }
    }

    /// `impl Name<T> {` and `use Name::*;` are not in the tree, but name a type.
    fn heads(&mut self, module: &'a str) {
        self.module = module;
        let heads: Vec<(u32, u32)> = self
            .words
            .iter()
            .filter_map(|&w| {
                let line = self.text.get(..w.0 as usize)?.rsplit('\n').next()?;
                let ends = match self.word(w) {
                    "impl" if line.is_empty() => '{',
                    "use" if line.trim().is_empty() => ';',
                    _ => return None,
                };
                let rest = self.text.get(w.1 as usize..)?;
                Some((w.1, w.1 + rest.find(ends).unwrap_or(0) as u32))
            })
            .collect();
        for (from, to) in heads {
            self.type_names.clear();
            self.types(from, to);
        }
    }

    fn item(&mut self, item: &'a Node) {
        self.module = module_of(&item.val);
        self.scope.clear();
        self.type_names.clear();
        self.until = item.span.end;
        let (from, to) = (item.span.start, item.span.end);
        // `fn Stack::push`, or `fn push` in an `impl`.
        let own = own_part(&item.val);
        let (owner, name) = own.rsplit_once("::").map_or(("", own), |(o, n)| (o, n));
        let found = self.claim(name, from, to);
        if !owner.is_empty() {
            if let Some(at) = found {
                let first = self.words.partition_point(|w| w.0 < from);
                let before = self.words.get(first).copied();
                if before.is_some_and(|w| w.1 < at.0 && self.word(w) == owner) {
                    if let Some(at) = self.claim(owner, from, at.0) {
                        let full = item.val.rsplit_once("::").map_or("", |(o, _)| o);
                        self.push(at, Key::Item(full.to_string()), false, Short::No);
                    }
                }
            }
        }
        if let Some(at) = found {
            self.push(at, Key::Item(item.val.clone()), true, Short::No);
        }
        for p in type_params(item) {
            if let Some(at) = self.claim(&p.val, from, to) {
                let key = Key::Local(self.file, at.0);
                self.push(at, key.clone(), true, Short::No);
                let mut local = self.new_local(&p.val, at, None, at.0);
                local.is_type = true;
                self.out.locals.push(local);
                self.type_names.push((&p.val, key));
            }
        }
        match item.kind {
            Kind::Fn => self.function(item),
            Kind::Struct => {
                for field in members(item) {
                    if let Some(at) = self.claim(&field.val, field.span.start, to) {
                        let key = Key::Member(item.val.clone(), field.val.clone());
                        self.push(at, key, true, Short::No);
                    }
                    if let Some(t) = field.kids.first() {
                        self.types(t.span.start, t.span.end);
                    }
                }
            }
            Kind::Enum => self.variants(item),
            _ => {
                if let [ty, value] = item.kids.as_slice() {
                    self.types(ty.span.start, ty.span.end);
                    self.node(value);
                }
            }
        }
    }

    fn function(&mut self, item: &'a Node) {
        let [params, ret, _, body, ..] = item.kids.as_slice() else {
            return;
        };
        for p in &params.kids {
            let found = self.claim(&p.val, p.span.start, p.span.end);
            let Some(written) = p.kids.first() else {
                continue;
            };
            self.types(written.span.start, written.span.end);
            if let Some(at) = found {
                let ty = written.ty.get();
                let ty = ty.map(|t| self.sigs.resolve_type(t, self.module, &[]));
                let mut local = self.new_local(&p.val, at, ty, body.span.start);
                local.is_param = true;
                local.mutable = p.kind == Kind::ParamMut;
                self.declare(&p.val, at, local, Short::No);
            }
        }
        self.types(ret.span.start, ret.span.end);
        self.node(body);
    }

    fn variants(&mut self, item: &'a Node) {
        let to = item.span.end;
        for v in members(item) {
            if let Some(at) = self.claim(&v.val, v.span.start, v.span.end) {
                let key = Key::Member(item.val.clone(), v.val.clone());
                self.push(at, key, true, Short::No);
            }
            for value in &v.kids {
                match (value.kind, value.kids.first()) {
                    (Kind::Param, Some(t)) => {
                        if let Some(at) = self.claim(&value.val, value.span.start, to) {
                            let owner = format!("{}::{}", item.val, v.val);
                            let key = Key::Member(owner, value.val.clone());
                            self.push(at, key, true, Short::No);
                        }
                        self.types(t.span.start, t.span.end);
                    }
                    _ => self.types(value.span.start, value.span.end),
                }
            }
        }
    }

    fn kids(&mut self, n: &'a Node) {
        for k in &n.kids {
            self.node(k);
        }
    }

    fn node(&mut self, n: &'a Node) {
        let (from, to) = (n.span.start, n.span.end);
        match (n.kind, n.kids.as_slice()) {
            (Kind::Block, _) => {
                let (mark, until) = (self.scope.len(), self.until);
                self.until = to;
                self.kids(n);
                self.scope.truncate(mark);
                self.until = until;
            }
            (Kind::Let | Kind::LetMut | Kind::LetTuple, [written, init]) => {
                let found: Vec<(&'a str, (u32, u32))> = names::all(&n.val)
                    .filter(|w| *w != "_")
                    .filter_map(|w| Some((w, self.claim(w, from, to)?)))
                    .collect();
                self.types(written.span.start, written.span.end);
                self.node(init);
                let whole = n.ty.get().or_else(|| init.ty.get());
                let parts = names::parts(&n.val);
                for (name, at) in found {
                    let ty = match &parts {
                        None => whole,
                        Some(parts) => {
                            let at = parts.iter().position(|p| names::variable(p).0 == name);
                            let inside = whole.and_then(|t| t.target().tuple_parts());
                            at.zip(inside).and_then(|(i, t)| t.get(i).copied())
                        }
                    };
                    let mut local = self.new_local(name, at, ty, to);
                    local.mutable =
                        n.kind == Kind::LetMut || names::changing(&n.val).iter().any(|c| c == name);
                    self.declare(name, at, local, Short::No);
                }
            }
            (Kind::Assign, _) => {
                self.value(&n.val, n);
                self.kids(n);
            }
            (Kind::ForRange | Kind::ForThrough, [start, end, body]) => {
                let found = self.claim(&n.val, from, start.span.start);
                self.node(start);
                self.node(end);
                let mark = self.scope.len();
                if let Some(at) = found {
                    let mut local = self.new_local(&n.val, at, start.ty.get(), body.span.start);
                    local.to = to;
                    self.declare(&n.val, at, local, Short::No);
                }
                self.node(body);
                self.scope.truncate(mark);
            }
            (Kind::ForEach, [items, body]) => {
                let found: Vec<(&'a str, (u32, u32))> = names::all(&n.val)
                    .filter(|w| *w != "_")
                    .filter_map(|w| Some((w, self.claim(w, from, items.span.start)?)))
                    .collect();
                self.node(items);
                let (first, second) = names::of_loop(&n.val);
                let over = items.ty.get().map(Ty::target);
                let mark = self.scope.len();
                for (name, at) in found {
                    let ty = over.and_then(|over| loop_type(over, first, second, name));
                    let mut local = self.new_local(name, at, ty, body.span.start);
                    local.to = to;
                    self.declare(name, at, local, Short::No);
                }
                self.node(body);
                self.scope.truncate(mark);
            }
            (Kind::Match, [value, arms @ ..]) => {
                self.node(value);
                let (mark, until) = (self.scope.len(), self.until);
                let mut body = None;
                for arm in arms {
                    // `a | b => ..` can be read as one arm for each, with the same body,
                    // and what they bind under one name is one variable.
                    let own = arm.kids.last().map(|b| b.span);
                    if own != body {
                        self.scope.truncate(mark);
                        body = own;
                    }
                    self.until = arm.span.end;
                    for k in &arm.kids {
                        match k.kind {
                            Kind::Block | Kind::Guard => self.node(k),
                            _ => self.pattern(k, mark),
                        }
                    }
                }
                self.scope.truncate(mark);
                self.until = until;
            }
            (Kind::Lambda, _) => {
                let (mark, until) = (self.scope.len(), self.until);
                self.until = to;
                for k in &n.kids {
                    match k.kind {
                        Kind::Bind => self.pattern(k, mark),
                        _ => self.node(k),
                    }
                }
                self.scope.truncate(mark);
                self.until = until;
            }
            (Kind::Var, _) => self.value(&n.val, n),
            (Kind::Field, [base]) => {
                self.node(base);
                let mut ty = base.ty.get();
                for f in n.val.split('.') {
                    ty = self.field(ty, f, from, to);
                }
            }
            (Kind::Call, _) => self.call(n),
            (Kind::StructLit, _) => self.literal(n),
            (Kind::Type, _) => self.types(from, to),
            _ => self.kids(n),
        }
    }

    fn call(&mut self, n: &'a Node) {
        let (from, to) = (n.span.start, n.span.end);
        let method = n.val.starts_with('.');
        let written = n.val.trim_start_matches('.');
        let mut args = n.kids.as_slice();
        if method {
            if let Some((receiver, rest)) = args.split_first() {
                self.node(receiver);
                args = rest;
            }
        }
        let local = self.lookup(written).filter(|_| !method);
        if let Some(local) = local {
            if let Some(at) = self.claim(written, from, to) {
                let key = self.key_of_local(local);
                self.push(at, key, false, Short::No);
            }
        } else {
            let full = target_of(n).map(str::to_string).or_else(|| {
                if is_builtin(written) {
                    return Some(written.to_string());
                }
                let found = self.sigs.find_function(written, self.module);
                found.map(|(f, _)| f)
            });
            if let Some(full) = full {
                self.path(written, &full, from, to);
            }
        }
        for a in args {
            self.node(a);
        }
    }

    fn literal(&mut self, n: &'a Node) {
        let (from, to) = (n.span.start, n.span.end);
        let owner = match is_tuple(&n.val) {
            true => None,
            false => target_of(n).map(str::to_string).or_else(|| {
                let found = self.sigs.find_type(&n.val, self.module);
                found.map(str::to_string)
            }),
        };
        let Some(owner) = owner else {
            return self.kids(n);
        };
        self.path(&n.val, &owner, from, to);
        for init in &n.kids {
            let Some(value) = init.kids.first() else {
                continue;
            };
            let at = self.claim(&init.val, init.span.start, init.span.end);
            let source = self
                .text
                .get(init.span.start as usize..init.span.end as usize);
            let is_short = value.kind == Kind::Var && source == Some(init.val.as_str());
            let short = if is_short { Short::Field } else { Short::No };
            if let Some(at) = at {
                let key = Key::Member(owner.clone(), init.val.clone());
                self.push(at, key, false, short);
                if is_short {
                    if let Some(local) = self.lookup(&value.val) {
                        let key = self.key_of_local(local);
                        self.push(at, key, false, Short::Variable);
                    }
                    continue;
                }
            }
            self.node(value);
        }
    }

    /// Declares what a pattern binds. A name that the arm has already, after `|`, is the
    /// same variable.
    fn bind(&mut self, name: &'a str, at: (u32, u32), ty: Option<Ty>, mark: usize, short: Short) {
        let before = self.scope.iter().skip(mark).find(|(w, _)| *w == name);
        if let Some((_, local)) = before {
            let key = self.key_of_local(*local);
            return self.push(at, key, false, short);
        }
        let local = self.new_local(name, at, ty, at.1);
        self.declare(name, at, local, short);
    }

    fn pattern(&mut self, p: &'a Node, mark: usize) {
        let (from, to) = (p.span.start, p.span.end);
        match p.kind {
            Kind::Bind => {
                // `(a, b)` binds the parts of a tuple.
                let parts = names::parts(&p.val);
                for name in names::all(&p.val).filter(|w| *w != "_") {
                    let ty = match &parts {
                        None => p.ty.get(),
                        Some(parts) => {
                            let i = parts.iter().position(|q| names::variable(q).0 == name);
                            let whole = p.ty.get().and_then(|t| t.target().tuple_parts());
                            i.zip(whole).and_then(|(i, t)| t.get(i).copied())
                        }
                    };
                    if let Some(at) = self.claim(name, from, to) {
                        self.bind(name, at, ty, mark, Short::No);
                    }
                }
                for t in &p.kids {
                    self.types(t.span.start, t.span.end);
                }
            }
            Kind::Pattern => {
                let target = target_of(p);
                let is_name = binding(p).first().is_some_and(|b| std::ptr::eq(*b, p))
                    && target.is_none()
                    && p.val != "_";
                if is_name {
                    if let Some(at) = self.claim(&p.val, from, to) {
                        self.bind(&p.val, at, p.ty.get(), mark, Short::No);
                    }
                    return;
                }
                if let Some(full) = target.filter(|_| !is_tuple(&p.val)) {
                    if !is_known_variant(&p.val) {
                        self.path(&p.val, full, from, to);
                    }
                }
                for k in &p.kids {
                    match (k.kind, k.kids.first()) {
                        (Kind::FieldInit, Some(inner)) => {
                            let at = self.claim(&k.val, k.span.start, k.span.end);
                            let source = self.text.get(k.span.start as usize..k.span.end as usize);
                            let is_short = inner.kind == Kind::Bind
                                && source.is_some_and(|s| !s.contains(':'));
                            let short = if is_short { Short::Field } else { Short::No };
                            if let (Some(at), Some(owner)) = (at, target) {
                                let key = Key::Member(owner.to_string(), k.val.clone());
                                self.push(at, key, false, short);
                            }
                            match at.filter(|_| is_short) {
                                Some(at) => {
                                    let name = names::variable(&inner.val).0;
                                    self.bind(name, at, inner.ty.get(), mark, Short::Variable);
                                }
                                None => self.pattern(inner, mark),
                            }
                        }
                        _ => self.pattern(k, mark),
                    }
                }
            }
            Kind::OneOf => {
                for k in &p.kids {
                    self.pattern(k, mark);
                }
            }
            _ => self.node(p),
        }
    }
}
