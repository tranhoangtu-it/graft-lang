//! Questions about a place or a name: what it is, where it is declared and used, and what
//! a file or the project declares.

use crate::ast::{category, members, Category, Kind, Node};
use crate::defs::own_part;
use crate::json::escape;
use crate::printer;

use super::describe::{self, markdown};
use super::index::{Key, Occurrence, Short};
use super::text::Lines;
use super::workspace::Proj;

/// The smallest expression around `offset` whose type the check found.
fn expression_at(n: &Node, offset: u32) -> Option<&Node> {
    if offset < n.span.start || offset > n.span.end {
        // A node can reach outside of what stands for it in the text.
        if !n.kind.is_item() {
            return n.kids.iter().find_map(|k| expression_at(k, offset));
        }
        return None;
    }
    let inner = n
        .kids
        .iter()
        .filter_map(|k| expression_at(k, offset))
        .min_by_key(|k| k.span.end.saturating_sub(k.span.start));
    inner.or_else(|| {
        let is_value =
            category(n.kind) == Some(Category::Expr) || matches!(n.kind, Kind::If | Kind::Match);
        (is_value && n.ty.get().is_some_and(|t| !t.is_open())).then_some(n)
    })
}

fn about(proj: &Proj, o: &Occurrence) -> Option<String> {
    let index = proj.index();
    match &o.key {
        Key::Local(..) => {
            let local = index.local(&o.key)?;
            if local.is_type {
                return Some(markdown(&format!("type parameter {}", local.name), ""));
            }
            let ty = local.ty.map_or("_".to_string(), |t| t.name());
            let how = match (local.is_param, local.mutable) {
                (true, true) => "mut ",
                (true, false) => "",
                (false, true) => "let mut ",
                (false, false) => "let ",
            };
            Some(markdown(&format!("{how}{}: {ty}", local.name), ""))
        }
        Key::Item(full) => {
            let (code, comment) = describe::item(proj, full)?;
            Some(markdown(&code, &comment))
        }
        Key::Member(owner, name) => {
            let (code, comment) = describe::member(proj, owner, name)?;
            Some(markdown(&code, &comment))
        }
        Key::Module(name) => Some(markdown(&format!("module {name}"), "")),
        Key::Builtin(name) => {
            let (_, code, comment) = describe::BUILTIN_HELP.iter().find(|h| h.0 == name)?;
            Some(markdown(code, comment))
        }
    }
}

pub fn hover(proj: &Proj, file: usize, offset: usize) -> String {
    let text = proj.text(file);
    let lines = proj.lines(file);
    let found = proj.index().at(file, offset);
    let named = found.and_then(|o| Some((about(proj, o)?, o.start as usize, o.end as usize)));
    let shown = named.or_else(|| {
        let items = proj.items_of(file).iter();
        let n = items
            .filter_map(|i| expression_at(i, offset as u32))
            .next()?;
        let ty = n.ty.get()?.name();
        Some((
            markdown(&ty, ""),
            n.span.start as usize,
            n.span.end as usize,
        ))
    });
    match shown {
        Some((value, start, end)) => format!(
            "{{\"contents\":{{\"kind\":\"markdown\",\"value\":{}}},\"range\":{}}}",
            escape(&value),
            lines.range(text, start, end)
        ),
        None => "null".to_string(),
    }
}

pub fn location(proj: &Proj, lines: &[Lines], file: usize, start: u32, end: u32) -> String {
    let range = match lines.get(file) {
        Some(l) => l.range(proj.text(file), start as usize, end as usize),
        None => super::text::range_json((0, 0), (0, 0)),
    };
    format!("{{\"uri\":{},\"range\":{range}}}", escape(proj.uri(file)))
}

fn all_lines(proj: &Proj) -> Vec<Lines> {
    (0..proj.units.len()).map(|f| proj.lines(f)).collect()
}

fn locations<'a>(proj: &Proj, found: impl Iterator<Item = &'a Occurrence>) -> String {
    let lines = all_lines(proj);
    let mut out: Vec<String> = found
        .map(|o| location(proj, &lines, o.file as usize, o.start, o.end))
        .collect();
    out.dedup();
    format!("[{}]", out.join(","))
}

pub fn definition(proj: &Proj, file: usize, offset: usize) -> String {
    let index = proj.index();
    let Some(o) = index.at(file, offset) else {
        return "null".to_string();
    };
    // A module is its files, or stands in one.
    if let Key::Module(name) = &o.key {
        let lines = all_lines(proj);
        let inside = proj.code.files.iter().enumerate();
        let files = inside
            .filter(|(_, f)| f.module == *name)
            .map(|(k, _)| location(proj, &lines, k, 0, 0));
        let declared = index.of_key(&o.key).filter(|o| o.is_declaration);
        let declared = declared.map(|o| location(proj, &lines, o.file as usize, o.start, o.end));
        let found: Vec<String> = files.chain(declared).collect();
        return format!("[{}]", found.join(","));
    }
    locations(proj, index.of_key(&o.key).filter(|o| o.is_declaration))
}

pub fn references(proj: &Proj, file: usize, offset: usize, with_declaration: bool) -> String {
    let index = proj.index();
    let Some(o) = index.at(file, offset) else {
        return "[]".to_string();
    };
    let found = index.of_key(&o.key);
    locations(
        proj,
        found.filter(|o| with_declaration || !o.is_declaration),
    )
}

/// The places of the same name in one file.
pub fn highlights(proj: &Proj, file: usize, offset: usize) -> String {
    let index = proj.index();
    let Some(o) = index.at(file, offset) else {
        return "[]".to_string();
    };
    let (text, lines) = (proj.text(file), proj.lines(file));
    let found = index.of_key(&o.key).filter(|o| o.file as usize == file);
    let out: Vec<String> = found
        .filter(|o| o.short != Short::Field)
        .map(|o| {
            let range = lines.range(text, o.start as usize, o.end as usize);
            format!("{{\"range\":{range}}}")
        })
        .collect();
    format!("[{}]", out.join(","))
}

/// The number the protocol has for the kind of a symbol.
fn kind_of(item: &Node) -> u8 {
    match item.kind {
        Kind::Fn if own_part(&item.val).contains("::") => 6,
        Kind::Fn => 12,
        Kind::Struct => 23,
        Kind::Enum => 10,
        _ => 14,
    }
}

/// Where the name of a declaration is, by the key it has.
fn declared(proj: &Proj, file: usize, key: &Key, or: &Node) -> (u32, u32) {
    let index = proj.index();
    let found = index
        .of_key(key)
        .find(|o| o.is_declaration && o.file as usize == file);
    found.map_or((or.span.start, or.span.start), |o| (o.start, o.end))
}

pub fn document_symbols(proj: &Proj, file: usize) -> String {
    let (text, lines) = (proj.text(file), proj.lines(file));
    let symbol = |name: &str, kind: u8, n: &Node, at: (u32, u32), inner: &[String]| {
        // The range of a symbol has to hold its name.
        let start = n.span.start.min(at.0) as usize;
        let end = n.span.end.max(at.1) as usize;
        format!(
            "{{\"name\":{},\"kind\":{kind},\"range\":{},\"selectionRange\":{},\"children\":[{}]}}",
            escape(name),
            lines.range(text, start, end),
            lines.range(text, at.0 as usize, at.1 as usize),
            inner.join(",")
        )
    };
    let mut out = Vec::new();
    for item in proj.items_of(file) {
        let parts: &[Node] = match item.kind {
            Kind::Struct | Kind::Enum => members(item),
            _ => &[],
        };
        let kind = if item.kind == Kind::Struct { 8 } else { 22 };
        let inner: Vec<String> = parts
            .iter()
            .filter(|m| !m.val.is_empty())
            .map(|m| {
                let key = Key::Member(item.val.clone(), m.val.clone());
                symbol(&m.val, kind, m, declared(proj, file, &key, m), &[])
            })
            .collect();
        // Those of a module inside of the file bear its name.
        let module = proj.code.files.get(file).map_or("", |f| &f.module);
        let name = match printer::inside_of(item, module) {
            "" => own_part(&item.val).to_string(),
            inside => format!("{inside}::{}", own_part(&item.val)),
        };
        if name.is_empty() {
            continue;
        }
        let at = declared(proj, file, &Key::Item(item.val.clone()), item);
        out.push(symbol(&name, kind_of(item), item, at, &inner));
    }
    format!("[{}]", out.join(","))
}

/// The items of a project whose names hold the letters of `query`, in order.
pub fn workspace_symbols(proj: &Proj, query: &str, out: &mut Vec<String>) {
    const MOST: usize = 500;
    let wanted: Vec<char> = query.to_lowercase().chars().collect();
    let matches = |name: &str| {
        let mut left = wanted.iter();
        let mut next = left.next();
        for c in name.to_lowercase().chars() {
            if next == Some(&c) {
                next = left.next();
            }
        }
        next.is_none()
    };
    let lines = all_lines(proj);
    for item in &proj.code.items {
        if out.len() >= MOST {
            break;
        }
        if !matches(&item.val) {
            continue;
        }
        let file = item.span.file as usize;
        let at = declared(proj, file, &Key::Item(item.val.clone()), item);
        let symbol = format!(
            "{{\"name\":{},\"kind\":{},\"location\":{}}}",
            escape(&item.val),
            kind_of(item),
            location(proj, &lines, file, at.0, at.1)
        );
        if !out.contains(&symbol) {
            out.push(symbol);
        }
    }
}
