//! What to say about a name: its declaration and the comment above it, for what the
//! program declares, what the library has and what the compiler knows by name.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::ast::{members, Kind, Node, EMPTY_LINE};
use crate::link::Os;
use crate::prelude;
use crate::printer;
use crate::project::Project;

use super::workspace::Proj;

/// The functions the compiler knows by name: how they are called and what they do.
pub const BUILTIN_HELP: &[(&str, &str, &str)] = &[
    (
        "print",
        "print(format: string, values..)",
        "Writes a line to the output. `{}` in the format stands for a value.",
    ),
    (
        "print_text",
        "print_text(text: string)",
        "Writes a text to the output, without ending the line.",
    ),
    (
        "eprint",
        "eprint(format: string, values..)",
        "Writes a line to the error output.",
    ),
    (
        "format",
        "format(format: string, values..) -> string",
        "The text that `print` would write.",
    ),
    (
        "panic",
        "panic(format: string, values..)",
        "Ends the program with this message.",
    ),
    (
        "assert",
        "assert(condition: bool, format: string, values..)",
        "Ends the program if the condition does not hold.",
    ),
    (
        "assert_eq",
        "assert_eq(a, b, format: string, values..)",
        "Ends the program if the two values are not equal.",
    ),
    (
        "len",
        "len(value) -> i64",
        "How many elements a list, a string or a collection has.",
    ),
    ("clone", "clone(value) -> T", "A copy of the value."),
    (
        "to_string",
        "to_string(value) -> string",
        "The value as text.",
    ),
    ("to_f64", "to_f64(value) -> f64", "The number as an `f64`."),
    (
        "to_f32",
        "to_f32(value) -> f32",
        "The `f32` closest to the number.",
    ),
    ("to_i64", "to_i64(value) -> i64", "The number as an `i64`."),
    ("to_u64", "to_u64(value) -> u64", "The number as a `u64`."),
    ("to_u32", "to_u32(value) -> u32", "The number as a `u32`."),
    ("to_u16", "to_u16(value) -> u16", "The number as a `u16`."),
    (
        "to_u128",
        "to_u128(value) -> u128",
        "The number as a `u128`.",
    ),
    (
        "to_i128",
        "to_i128(value) -> i128",
        "The number as an `i128`.",
    ),
    ("to_u8", "to_u8(value) -> u8", "The number as a `u8`."),
    ("to_i32", "to_i32(value) -> i32", "The number as an `i32`."),
    ("to_i16", "to_i16(value) -> i16", "The number as an `i16`."),
    ("to_i8", "to_i8(value) -> i8", "The number as an `i8`."),
    (
        "exit",
        "exit(code: i64)",
        "Ends the program with this code.",
    ),
    ("some", "some(value) -> option<T>", "A value that is there."),
    ("none", "none -> option<T>", "No value."),
    ("ok", "ok(value) -> result<T, E>", "What went well."),
    ("err", "err(error) -> result<T, E>", "What went wrong."),
];

/// The library as a project, read when it is first asked about.
pub struct Library {
    pub code: Project,
    by_name: HashMap<String, usize>,
}

impl Library {
    pub fn item(&self, name: &str) -> Option<&Node> {
        self.code.items.get(*self.by_name.get(name)?)
    }

    pub fn declaration(&self, item: &Node) -> String {
        let text = self.code.files.get(item.span.file as usize);
        declaration(text.map_or("", |f| &f.text), item)
    }
}

pub fn library() -> Option<&'static Library> {
    static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
    let read = || {
        let code = prelude::project(Os::host()).ok()?;
        let named = code.items.iter().enumerate();
        let by_name = named.map(|(i, item)| (item.val.clone(), i)).collect();
        Some(Library { code, by_name })
    };
    LIBRARY.get_or_init(read).as_ref()
}

/// The comment that belongs to an item: what stands right above it.
pub fn comment(node: &Node) -> String {
    let after = node.comments.iter().rposition(|c| c == EMPTY_LINE);
    let lines = node.comments.get(after.map_or(0, |i| i + 1)..);
    lines.unwrap_or_default().join("\n")
}

/// Without the comments in it, which are said apart.
fn bare(node: &Node) -> Node {
    let mut copy = node.clone();
    fn strip(n: &mut Node) {
        n.comments.clear();
        n.end_comments.clear();
        n.kids.iter_mut().for_each(strip);
    }
    strip(&mut copy);
    copy
}

/// The signature of a function as it is written, or all of another item.
pub fn declaration(text: &str, item: &Node) -> String {
    if item.kind != Kind::Fn {
        return printer::print_snippet(&bare(item));
    }
    let body = item.kids.get(3).map_or(0, |b| b.span.start as usize);
    let written = text.get(item.span.start as usize..body).unwrap_or_default();
    let written = written.trim_end();
    let is_head = written.starts_with("fn ") || written.starts_with("pub ");
    if is_head {
        return written.to_string();
    }
    let printed = printer::print_snippet(&bare(item));
    let head = printed.split(" {").next().unwrap_or_default();
    head.to_string()
}

/// A name of the program or the library: its declaration and its comment.
pub fn item(proj: &Proj, full: &str) -> Option<(String, String)> {
    if let Some(found) = proj.code.items.iter().find(|i| i.val == full) {
        let text = proj.text(found.span.file as usize);
        return Some((declaration(text, found), comment(found)));
    }
    let library = library()?;
    let found = library.item(full)?;
    Some((library.declaration(found), comment(found)))
}

/// A field or a variant of the type or the variant `owner`.
pub fn member(proj: &Proj, owner: &str, name: &str) -> Option<(String, String)> {
    let types = &proj.code.items;
    if let Some(found) = types
        .iter()
        .find(|i| i.val == owner && i.kind.is_type_item())
    {
        let part = members(found).iter().find(|m| m.val == name)?;
        let text = match (found.kind, part.kids.as_slice()) {
            (Kind::Struct, [ty]) => format!("{owner}.{name}: {}", ty.val),
            _ => format!("{owner}::{}", printer::print_snippet(&bare(part))),
        };
        return Some((text, comment(part)));
    }
    // A named value of a variant: `E::V` and the name.
    let (outer, variant) = owner.rsplit_once("::")?;
    let found = types.iter().find(|i| i.val == outer)?;
    let part = members(found).iter().find(|m| m.val == variant)?;
    let value = part.kids.iter().find(|k| k.val == name)?;
    let ty = value.kids.first()?;
    Some((format!("{owner}.{name}: {}", ty.val), String::new()))
}

/// Markdown with the code and what is said about it.
pub fn markdown(code: &str, comment: &str) -> String {
    let mut out = format!("```graft\n{code}\n```");
    if !comment.is_empty() {
        out.push_str("\n\n");
        out.push_str(comment);
    }
    out
}
