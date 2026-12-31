//! What can be written at the cursor, and what a call that is being written takes. The
//! text there is seldom complete, so the function around the cursor is read again with
//! what is not finished taken out.

use std::collections::HashSet;

use crate::ast::{Kind, Node};
use crate::check;
use crate::defs::{last_part, module_of, own_part, written_type, BUILTINS};
use crate::json::escape;
use crate::lexer::{lex_all, T};
use crate::parser::{modules_in, parse_one_of};
use crate::types::{is_tuple, Ty, BUILTIN_TYPES, SEALED_TYPES, TUPLE_FIELDS};

use super::describe::{self, library, BUILTIN_HELP};
use super::index::{Index, Local};
use super::recover::{blank_before, item_around, parse_around_errors};
use super::text::floor;
use super::workspace::Proj;

/// Stands where the cursor is while the function around it is read.
const MARK: &str = "__graft_c";

/// Functions of the library that are there for what forms of Rust are read into.
const INTERNAL: [&str; 14] = [
    "place_of",
    "first_place",
    "last_place",
    "try_fold_ok",
    "try_fold_flow",
    "try_fold_any",
    "try_for_each_ok",
    "try_for_each_flow",
    "try_for_each_any",
    "flatten_some",
    "flatten_ok",
    "zip_from",
    "change_each",
    "chunks_exact",
];

const KEYWORDS: [&str; 24] = [
    "fn", "let", "mut", "if", "else", "while", "for", "in", "match", "return", "break", "continue",
    "loop", "struct", "enum", "const", "true", "false", "uses", "io", "as", "impl", "some", "none",
];

/// The kinds of completion items in the protocol.
const METHOD: u8 = 2;
const FUNCTION: u8 = 3;
const FIELD: u8 = 5;
const VARIABLE: u8 = 6;
const MODULE: u8 = 9;
const ENUM: u8 = 13;
const KEYWORD: u8 = 14;
const VARIANT: u8 = 20;
const CONSTANT: u8 = 21;
const STRUCT: u8 = 22;

struct Items {
    out: Vec<String>,
    seen: HashSet<String>,
}

impl Items {
    fn add(&mut self, label: &str, kind: u8, detail: &str, doc: &str, rank: u8) {
        let is_hidden = label.is_empty() || label.contains("__") || INTERNAL.contains(&label);
        if is_hidden || !self.seen.insert(label.to_string()) {
            return;
        }
        let mut item = format!(
            "{{\"label\":{},\"kind\":{kind},\"sortText\":{}",
            escape(label),
            escape(&format!("{rank}{label}"))
        );
        if !detail.is_empty() {
            item.push_str(&format!(",\"detail\":{}", escape(detail)));
        }
        if !doc.is_empty() {
            item.push_str(&format!(
                ",\"documentation\":{{\"kind\":\"markdown\",\"value\":{}}}",
                escape(doc)
            ));
        }
        item.push('}');
        self.out.push(item);
    }
}

/// The function around the cursor, read and checked with the marker in it.
struct Around {
    item: Node,
    index: Index,
}

fn contains_mark(n: &Node) -> bool {
    n.val.contains(MARK) || n.kids.iter().any(contains_mark)
}

/// The braces that are still open at the end of a text.
fn open_braces(text: &str) -> usize {
    let mut errors = Vec::new();
    let tokens = lex_all(text, &mut errors);
    tokens.iter().fold(0usize, |open, t| match t.t {
        T::LBrace => open + 1,
        T::RBrace => open.saturating_sub(1),
        _ => open,
    })
}

/// Reads the item around the cursor with `mark` in the place of the word from `start` to
/// `end`, closing what was left open behind it until it parses. The rest of the file is
/// blank meanwhile, so what is broken there is not in the way.
fn around(proj: &Proj, file: usize, start: usize, end: usize, mark: &str) -> Option<Around> {
    let text = proj.text(file);
    let module = proj.code.files.get(file).map_or("", |f| &f.module);
    let beside = &proj.beside;
    // The item is read without the module around it in the file.
    let inside = modules_in(text, module);
    let mut inside = inside.iter().rev();
    let inside = inside.find(|(from, to, ..)| (*from..*to).contains(&(start as u32)));
    let module = inside.map_or(module, |(.., name)| name);
    let (from, to) = item_around(text, start);
    let text = blank_before(text.get(..to.max(end))?, from);
    let (before, after) = (text.get(..start)?, text.get(end..)?);
    let line = after.find('\n').unwrap_or(after.len());
    let (this_line, rest) = after.split_at(line);
    const ENDS: [&str; 8] = [";", "", " {}", ");", ")", ") {}", "];", "));"];
    // The line of the cursor alone, for when what stands before it is in the way.
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let whole = format!("{before}{mark}{this_line}{rest}");
    let closed = ENDS.iter().map(|e| format!("{before}{mark}{e}{rest}"));
    let alone = format!("{}{mark};{rest}", &before[..line_start]);
    let candidates: Vec<String> = std::iter::once(whole)
        .chain(closed)
        .chain([alone])
        .map(|mut c| {
            let open = open_braces(&c);
            c.push_str(&"\n}".repeat(open));
            c
        })
        .collect();
    let marked = |items: Vec<Node>| items.into_iter().find(contains_mark);
    let found = candidates.iter().find_map(|c| {
        let parsed = parse_one_of(c, file as u32, module, beside).ok()?;
        Some((c, marked(parsed.items)?))
    });
    // None parses: keep what can be read of the first that still has the marker.
    let found = found.or_else(|| {
        candidates
            .iter()
            .step_by(candidates.len() - 1)
            .find_map(|c| {
                let errors = parse_one_of(c, file as u32, module, beside).err()?;
                let items = parse_around_errors(c, file as u32, module, beside, &errors);
                Some((c, marked(items)?))
            })
    });
    let (candidate, item) = found?;
    check::check_function(&proj.code, &proj.sigs, &item);
    let index = Index::of_item(proj, file, candidate, &item);
    Some(Around { item, index })
}
/// The type of what stands before the `.` at the marker.
fn receiver_in(n: &Node) -> Option<Ty> {
    let is_call = n.kind == Kind::Call && n.val.trim_start_matches('.') == MARK;
    let found = match is_call {
        true => n.kids.first().and_then(|r| r.ty.get()),
        false => None,
    };
    found.or_else(|| n.kids.iter().find_map(receiver_in))
}

/// The type of `a.b.c` before the offset, by the variables that can be used there.
fn path_type(proj: &Proj, index: &Index, file: usize, offset: usize, path: &str) -> Option<Ty> {
    let mut parts = path.split('.');
    let head = parts.next()?;
    let local = in_scope(index, file, offset).find(|l| l.name == head)?;
    let mut ty = local.ty?;
    for field in parts {
        while let Some((inner, _)) = ty.target().behind() {
            ty = inner;
        }
        let Ty::Named(owner, args) = ty.target() else {
            return None;
        };
        let def = proj.sigs.type_def(owner).filter(|d| !d.is_enum)?;
        let at = def.position(field)?;
        ty = *def.types_inside(at, args).get(at)?;
    }
    Some(ty)
}

/// The variables that can be used at an offset, the innermost first.
fn in_scope(index: &Index, file: usize, offset: usize) -> impl Iterator<Item = &Local> {
    let (file, offset) = (file as u32, offset as u32);
    index
        .locals
        .iter()
        .rev()
        .filter(move |l| !l.is_type && l.file == file && l.from <= offset && offset <= l.to)
}

/// The module of the library with the functions for a type, and one for more of them.
fn modules_of(ty: Ty) -> Vec<&'static str> {
    match ty.target() {
        Ty::Vec(_) | Ty::Arr(..) | Ty::Slice(..) => vec!["vec"],
        Ty::String => vec!["string"],
        Ty::I64 => vec!["i64"],
        Ty::Int(kind) => vec![kind.name(), "i64"],
        Ty::F64 => vec!["f64"],
        Ty::F32 => vec!["f32"],
        Ty::Char => vec!["char", "i64"],
        Ty::Bool => vec!["bool"],
        Ty::Named(name, _) if BUILTIN_TYPES.contains(&name) => match ty.target().items() {
            Some(_) => vec![name, "vec"],
            None => vec![name],
        },
        _ => Vec::new(),
    }
}

/// Whether a value of type `got` can be the first argument for a parameter of `param`.
fn takes(param: Ty, got: Ty) -> bool {
    match (param.target(), got.target()) {
        (Ty::Param(_), _) => true,
        (Ty::Named(a, _), Ty::Named(b, _)) => a == b,
        (Ty::Slice(..) | Ty::Vec(_), g) => g.element().is_some(),
        (a, b) => a == b,
    }
}

fn param_type(proj: &Proj, f: &Node, p: &Node) -> Option<Ty> {
    let written = written_type(p.kids.first()?);
    Some(proj.sigs.resolve_type(written, module_of(&f.val), &[]))
}

/// The functions of the program and the library that can be called on a value of `ty`.
fn methods(proj: &Proj, ty: Ty) -> Vec<(&Node, bool)> {
    let own = proj.code.items.iter().filter(move |f| {
        let first = (f.kind == Kind::Fn).then(|| f.kids.first()?.kids.first());
        let first = first.flatten().and_then(|p| param_type(proj, f, p));
        first.is_some_and(|p| takes(p, ty))
    });
    let mut found: Vec<(&Node, bool)> = own.map(|f| (f, false)).collect();
    if let Some(library) = library() {
        for module in modules_of(ty) {
            let prefix = format!("std::{module}::");
            let of_module = library.code.items.iter().filter(|f| {
                let has_first = f.kids.first().is_some_and(|p| !p.kids.is_empty());
                f.kind == Kind::Fn && has_first && f.val.starts_with(&prefix)
            });
            found.extend(of_module.map(|f| (f, true)));
        }
    }
    found
}

fn has_length(ty: Ty) -> bool {
    ty == Ty::String || ty.element().is_some() || ty.items().is_some()
}

/// Signature and comment of a function found by `methods`.
fn told(proj: &Proj, f: &Node, is_library: bool) -> (String, String) {
    match library().filter(|_| is_library) {
        Some(library) => (library.declaration(f), describe::comment(f)),
        None => {
            let text = proj.text(f.span.file as usize);
            (describe::declaration(text, f), describe::comment(f))
        }
    }
}

fn members(proj: &Proj, ty: Ty, items: &mut Items) {
    if let Ty::Named(name, args) = ty.target() {
        if is_tuple(name) {
            for (i, t) in args.iter().enumerate().take(TUPLE_FIELDS.len()) {
                items.add(TUPLE_FIELDS[i], FIELD, &t.name(), "", 0);
            }
        } else if let Some(def) = proj.sigs.type_def(name).filter(|d| !d.is_enum) {
            if !SEALED_TYPES.contains(&name) {
                for (at, m) in def.members.iter().enumerate() {
                    let inside = def.types_inside(at, args);
                    let ty = inside.get(at).map_or(String::new(), |t| t.name());
                    items.add(&m.name, FIELD, &ty, "", 0);
                }
            }
        }
    }
    for (f, is_library) in methods(proj, ty) {
        let (signature, comment) = told(proj, f, is_library);
        let rank = if is_library { 2 } else { 1 };
        items.add(last_part(&f.val), METHOD, &signature, &comment, rank);
    }
    for (name, signature, help) in BUILTIN_HELP {
        let fits = match *name {
            "clone" => true,
            "len" => has_length(ty.target()),
            "to_string" => true,
            n if n.starts_with("to_") => ty.target().is_scalar(),
            _ => false,
        };
        if fits {
            items.add(name, METHOD, signature, help, 3);
        }
    }
    // What an `Arc` or a lock that is held leads to is used as if it stood there.
    if let Some((inner, _)) = ty.target().behind() {
        members(proj, inner, items);
    }
}

/// An item of the program or the library, under `label`.
fn add_item(proj: &Proj, item: &Node, label: &str, is_library: bool, rank: u8, items: &mut Items) {
    let (kind, detail, comment) = match item.kind {
        Kind::Fn => {
            let (signature, comment) = told(proj, item, is_library);
            (FUNCTION, signature, comment)
        }
        Kind::Struct => (STRUCT, String::new(), describe::comment(item)),
        Kind::Enum => (ENUM, String::new(), describe::comment(item)),
        _ => (CONSTANT, String::new(), describe::comment(item)),
    };
    items.add(label, kind, &detail, &comment, rank);
}

/// What follows `owner::`.
fn qualified(proj: &Proj, file: usize, owner: &str, items: &mut Items) {
    let module = proj.code.files.get(file).map_or("", |f| &f.module);
    if let Some(full) = proj.sigs.find_type(owner, module) {
        if let Some(def) = proj.sigs.type_def(full).filter(|d| d.is_enum) {
            for m in &def.members {
                items.add(&m.name, VARIANT, full, "", 0);
            }
        }
    }
    let inside = [format!("{owner}::"), format!("{module}::{owner}::")];
    let all = proj.code.items.iter().map(|i| (i, false));
    let of_library = library().map(|l| l.code.items.iter().map(|i| (i, true)));
    let full = format!("std::{owner}::");
    for (item, is_library) in all.chain(of_library.into_iter().flatten()) {
        let rest = match is_library {
            true => item
                .val
                .strip_prefix(&full)
                .or_else(|| item.val.strip_prefix(&format!("{owner}::"))),
            false => inside
                .iter()
                .find_map(|p| item.val.strip_prefix(p.as_str())),
        };
        match rest.map(|r| r.split_once("::")) {
            Some(None) => add_item(proj, item, rest.unwrap_or_default(), is_library, 1, items),
            Some(Some((deeper, _))) => items.add(deeper, MODULE, "", "", 2),
            None => {}
        }
    }
}

/// What can stand where a name starts.
fn names(proj: &Proj, file: usize, offset: usize, index: &Index, items: &mut Items) {
    for local in in_scope(index, file, offset) {
        let ty = local.ty.map_or(String::new(), |t| t.name());
        items.add(&local.name, VARIABLE, &ty, "", 0);
    }
    let module = proj.code.files.get(file).map_or("", |f| &f.module);
    for item in &proj.code.items {
        let owner = module_of(&item.val);
        let label = match owner == module || owner.is_empty() {
            true => own_part(&item.val),
            false => {
                let first = owner.split("::").next().unwrap_or(owner);
                items.add(first, MODULE, "", "", 3);
                item.val.as_str()
            }
        };
        add_item(proj, item, label, false, 1, items);
    }
    if let Some(library) = library() {
        for item in &library.code.items {
            let plain = item.val.strip_prefix("std::").unwrap_or(&item.val);
            if !plain.contains("::") {
                add_item(proj, item, plain, true, 4, items);
            }
        }
    }
    for (name, signature, help) in BUILTIN_HELP {
        items.add(name, FUNCTION, signature, help, 2);
    }
    for name in BUILTIN_TYPES {
        items.add(name, STRUCT, "", "", 5);
    }
    for word in KEYWORDS {
        items.add(word, KEYWORD, "", "", 6);
    }
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Whether the offset is in a comment, or in a string and not between `{` and `}` there.
fn is_in_text(text: &str, offset: usize) -> bool {
    let line = text.get(..offset).unwrap_or_default();
    let line = line.rsplit('\n').next().unwrap_or_default();
    let (mut quote, mut hole, mut escaped, mut last) = (None, false, false, ' ');
    for c in line.chars() {
        match quote {
            Some(_) if escaped => escaped = false,
            Some(_) if c == '\\' => escaped = true,
            Some(q) if c == q && !hole => quote = None,
            Some('"') if c == '{' => hole = last != '{',
            Some('"') if c == '}' => hole = false,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '/' && last == '/' => return true,
            None => {}
        }
        last = c;
    }
    quote.is_some() && !hole
}

/// The path of names that ends at `end`: `a.b` or `m::f`.
fn path_before(text: &str, end: usize) -> &str {
    let b = text.as_bytes();
    let mut at = end;
    while at > 0 && (is_word_byte(b[at - 1]) || matches!(b[at - 1], b'.' | b':')) {
        at -= 1;
    }
    text.get(at..end).unwrap_or_default()
}

pub fn completion(proj: &Proj, file: usize, offset: usize) -> String {
    let text = proj.text(file);
    let offset = floor(text, offset);
    let mut items = Items {
        out: Vec::new(),
        seen: HashSet::new(),
    };
    if !is_in_text(text, offset) {
        fill(proj, file, offset, &mut items);
    }
    format!(
        "{{\"isIncomplete\":false,\"items\":[{}]}}",
        items.out.join(",")
    )
}

fn fill(proj: &Proj, file: usize, offset: usize, items: &mut Items) {
    let text = proj.text(file);
    let b = text.as_bytes();
    let mut start = offset;
    while start > 0 && is_word_byte(b[start - 1]) {
        start -= 1;
    }
    let mut end = offset;
    while end < b.len() && is_word_byte(b[end]) {
        end += 1;
    }
    let before = text.get(..start).unwrap_or_default();
    if let Some(owner) = before.strip_suffix("::") {
        let owner = path_before(text, owner.len());
        return qualified(proj, file, owner, items);
    }
    if before.ends_with('.') && !before.ends_with("..") {
        let found = around(proj, file, start, end, &format!("{MARK}()"));
        let ty = found.as_ref().and_then(|a| receiver_in(&a.item));
        let ty = ty.filter(|t| !t.is_open()).or_else(|| {
            let path = path_before(text, start - 1);
            let index = found.as_ref().map_or_else(|| proj.index(), |a| &a.index);
            path_type(proj, index, file, start, path)
        });
        if let Some(ty) = ty {
            members(proj, ty, items);
        }
        return;
    }
    // A number is being written.
    if b.get(start).is_some_and(u8::is_ascii_digit) {
        return;
    }
    let found = around(proj, file, start, end, MARK);
    let index = found.as_ref().map_or_else(|| proj.index(), |a| &a.index);
    names(proj, file, start, index, items);
}

/// The call around the offset: the name that is called with its place, and how many
/// arguments stand before the cursor.
fn open_call(text: &str, offset: usize) -> Option<(usize, usize, usize)> {
    let mut errors = Vec::new();
    let tokens = lex_all(text.get(..offset)?, &mut errors);
    // What is open: the token that opened it and the commas in it.
    let mut open: Vec<(usize, usize)> = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        match t.t {
            T::LParen | T::LBracket | T::LBrace => open.push((i, 0)),
            T::RParen | T::RBracket | T::RBrace => {
                open.pop();
            }
            T::Comma => {
                if let Some(last) = open.last_mut() {
                    last.1 += 1;
                }
            }
            _ => {}
        }
    }
    for &(i, commas) in open.iter().rev() {
        match tokens.get(i).map(|t| &t.t) {
            Some(T::LBrace) => return None,
            Some(T::LParen) => {
                let name = i.checked_sub(1).and_then(|p| tokens.get(p));
                if let Some(name) = name.filter(|n| matches!(n.t, T::Ident(_))) {
                    return Some((name.start as usize, name.end as usize, commas));
                }
            }
            _ => {}
        }
    }
    None
}

/// The parameters in a signature, as offsets in UTF-16 units.
fn parameters(label: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let (mut depth, mut from, mut units, mut last) = (0i32, None, 0, ' ');
    for c in label.chars() {
        match c {
            '(' | '[' | '<' => {
                depth += 1;
                if c == '(' && depth == 1 {
                    from = Some(units + 1);
                }
            }
            '>' if last == '-' => {}
            ')' | ']' | '>' => {
                depth -= 1;
                if c == ')' && depth == 0 {
                    if let Some(from) = from.filter(|f| *f < units) {
                        found.push((from, units));
                    }
                    break;
                }
            }
            ',' if depth == 1 => {
                if let Some(start) = from {
                    found.push((start, units));
                }
                // The space after the comma is not part of the next one.
                from = Some(units + 2);
            }
            _ => {}
        }
        units += c.len_utf16();
        last = c;
    }
    found
}

fn signature(label: &str, comment: &str, active: usize) -> String {
    let params: Vec<String> = parameters(label)
        .iter()
        .map(|(a, b)| format!("{{\"label\":[{a},{b}]}}"))
        .collect();
    format!(
        "{{\"label\":{},\"documentation\":{{\"kind\":\"markdown\",\"value\":{}}},\"parameters\":[{}],\"activeParameter\":{active}}}",
        escape(label),
        escape(comment),
        params.join(",")
    )
}

pub fn signature_help(proj: &Proj, file: usize, offset: usize) -> String {
    let text = proj.text(file);
    let offset = floor(text, offset);
    let Some((start, end, commas)) = open_call(text, offset) else {
        return "null".to_string();
    };
    let written = text.get(start..end).unwrap_or_default();
    let is_method = written.contains('.') || text.get(..start).is_some_and(|t| t.ends_with('.'));
    let name = written.rsplit('.').next().unwrap_or(written);
    let module = proj.code.files.get(file).map_or("", |f| &f.module);
    let mut found: Vec<(String, String)> = Vec::new();
    let mut active = commas;
    if is_method {
        let at = end - name.len();
        let around = around(proj, file, at, end, &format!("{MARK}()"));
        let ty = around.as_ref().and_then(|a| receiver_in(&a.item));
        if let Some(ty) = ty {
            let all = methods(proj, ty).into_iter();
            let named = all.filter(|(f, _)| last_part(&f.val) == name);
            found = named.map(|(f, l)| told(proj, f, l)).collect();
        }
        // What stands before the `.` is the first parameter.
        active += 1;
    } else if let Some((full, _)) = proj.sigs.find_function(name, module) {
        found.extend(describe::item(proj, &full));
    }
    if found.is_empty() {
        let helped = BUILTIN_HELP.iter().find(|h| h.0 == name);
        found.extend(helped.map(|h| (h.1.to_string(), h.2.to_string())));
        if BUILTINS.contains(&name) && is_method {
            active = commas + 1;
        }
    }
    if found.is_empty() {
        return "null".to_string();
    }
    let all: Vec<String> = found.iter().map(|(l, c)| signature(l, c, active)).collect();
    format!(
        "{{\"signatures\":[{}],\"activeSignature\":0,\"activeParameter\":{active}}}",
        all.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_are_found_in_a_signature() {
        let label = "fn f<T>(a: map<string, T>, b: fn(T) -> i64) -> i64";
        let parts: Vec<&str> = parameters(label)
            .iter()
            .filter_map(|&(a, b)| label.get(a..b))
            .collect();
        assert_eq!(parts, ["a: map<string, T>", "b: fn(T) -> i64"]);
        assert!(parameters("fn f()").is_empty());
    }

    #[test]
    fn strings_and_comments_are_told_from_code() {
        let is = |t: &str| is_in_text(t, t.len());
        assert!(is("// a.") && is("let s = \"a.") && is("\"{{a."));
        assert!(!is("let s = \"a {b.") && !is("let s = \"x\"; a."));
    }
}
