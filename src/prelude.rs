//! The library: Graft source that is part of the compiler. A function of it is
//! checked and compiled the first time a program needs it, and only the functions a
//! program needs are linked into it.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use crate::ast::{Kind, Node};
use crate::check;
use crate::defs::{self, Signatures, LIBRARY, RESERVED_PREFIX};
use crate::lexer::SyntaxError;
use crate::link::Os;
use crate::parser::parse_file;
use crate::project::{Project, SourceFile};

/// The path the diagnostics of the library carry.
pub const PATH: &str = "<library>";

/// The files of the library: the module below `std` their functions are in, and
/// the source. Types and names starting with `__` are in no module.
const SHARED: &[(&str, &str)] = &[
    ("", include_str!("prelude/core.gft")),
    ("", include_str!("prelude/heap.gft")),
    ("", include_str!("prelude/output.gft")),
    ("", include_str!("prelude/number.gft")),
    ("", include_str!("prelude/io.gft")),
    ("i64", include_str!("prelude/i64.gft")),
    ("char", include_str!("prelude/char.gft")),
    ("f64", include_str!("prelude/f64.gft")),
    ("f64", include_str!("prelude/math.gft")),
    ("Ordering", include_str!("prelude/ordering.gft")),
    ("option", include_str!("prelude/option.gft")),
    ("result", include_str!("prelude/result.gft")),
    ("vec", include_str!("prelude/vec.gft")),
    ("string", include_str!("prelude/string.gft")),
    ("string", include_str!("prelude/unicode.gft")),
    ("map", include_str!("prelude/map.gft")),
    ("range", include_str!("prelude/range.gft")),
    ("set", include_str!("prelude/set.gft")),
    ("deque", include_str!("prelude/deque.gft")),
    ("heap", include_str!("prelude/priority.gft")),
    ("BinaryHeap", include_str!("prelude/binary_heap.gft")),
    ("big", include_str!("prelude/big.gft")),
];
const WINDOWS: &str = include_str!("prelude/windows.gft");
const LINUX: &str = include_str!("prelude/linux.gft");

/// The files of the library for one system, in order.
fn sources(os: Os) -> impl Iterator<Item = (&'static str, &'static str)> {
    let system = match os {
        Os::Windows => WINDOWS,
        Os::Linux => LINUX,
    };
    SHARED.iter().copied().chain([("", system)])
}

/// Gives an item of the library its full name.
fn in_library(mut item: Node, module: &str) -> Node {
    if !item.kind.is_type_item() && !item.val.starts_with(RESERVED_PREFIX) {
        item.val = match module {
            "" => format!("{LIBRARY}::{}", item.val),
            m => format!("{LIBRARY}::{m}::{}", item.val),
        };
    }
    item
}

/// The library for `os` as a project, to check or inspect.
pub fn project(os: Os) -> Result<Project, String> {
    let mut files = Vec::new();
    let mut items = Vec::new();
    for (module, text) in sources(os) {
        let parsed = parse_file(text, files.len() as u32).map_err(|e| broken(&e))?;
        items.extend(parsed.items.into_iter().map(|i| in_library(i, module)));
        files.push(SourceFile::new(PATH, text));
    }
    Ok(Project { files, items })
}

fn broken(e: &SyntaxError) -> String {
    format!("the library does not parse: {e:?}")
}

/// The items of a file of the library, each as its text. The files are canonical, so
/// an item ends with the first `}` or, for a constant, the first `;` that ends its
/// line and stands no deeper than the item itself.
/// Each comes with the number of lines before it.
fn split_items(file: &'static str) -> Vec<(u32, &'static str)> {
    let mut items = Vec::new();
    let mut start = None;
    let mut at = 0;
    for (above, line) in (0..).zip(file.split_inclusive('\n')) {
        let text = line.trim_end();
        let begins = ["fn ", "struct ", "enum ", "const "]
            .iter()
            .any(|word| text.starts_with(word));
        if begins {
            start = Some((above, at));
        }
        at += line.len();
        let ends = match text.as_bytes() {
            [b'}' | b']', ..] => true,
            _ => begins && text.ends_with([';', '}']),
        };
        if let (true, Some((above, from))) = (ends && !text.ends_with('{'), start) {
            items.push((above, &file[from..at]));
            start = None;
        }
    }
    items
}

/// A function without what it does: all that is known of it until it is needed.
fn declaration(item: &str) -> String {
    let end = item.find("{\n").or_else(|| item.find("{\r"));
    match end {
        Some(end) if item.starts_with("fn ") => format!("{}{{}}", &item[..end]),
        _ => item.to_string(),
    }
}

/// A function of the library. Its body is parsed when a program needs it: few
/// programs need many of them, and all of them together would take most of the time a
/// small program takes to build.
struct Function {
    module: &'static str,
    file: u32,
    /// Lines of the file before it.
    above: u32,
    text: &'static str,
    parsed: OnceLock<Result<Node, String>>,
}

/// The library for one system.
pub(crate) struct Library {
    functions: HashMap<String, Function>,
    pub(crate) sigs: Signatures,
    /// The functions whose types are noted in their trees.
    checked: Mutex<HashSet<String>>,
}

pub(crate) fn library(os: Os) -> Result<&'static Library, String> {
    static WINDOWS: OnceLock<Result<Library, String>> = OnceLock::new();
    static LINUX: OnceLock<Result<Library, String>> = OnceLock::new();
    let cell = match os {
        Os::Windows => &WINDOWS,
        Os::Linux => &LINUX,
    };
    let load = || {
        let mut declared = Vec::new();
        let mut functions = HashMap::new();
        for (file, (module, source)) in sources(os).enumerate() {
            for (above, text) in split_items(source) {
                let item = parse_one(&declaration(text), file as u32, module)?;
                if item.kind == Kind::Fn {
                    let function = Function {
                        module,
                        file: file as u32,
                        above,
                        text,
                        parsed: OnceLock::new(),
                    };
                    functions.insert(item.val.clone(), function);
                }
                declared.push(item);
            }
        }
        Ok(Library {
            sigs: defs::library_signatures(&declared),
            functions,
            checked: Mutex::new(HashSet::new()),
        })
    };
    cell.get_or_init(load).as_ref().map_err(Clone::clone)
}

/// Adds to the line of every node the lines that were left out before its text.
fn move_down(n: &Node, lines: u32) {
    n.line.set(n.line.get() + lines);
    for kid in &n.kids {
        move_down(kid, lines);
    }
}

fn parse_one(text: &str, file: u32, module: &str) -> Result<Node, String> {
    let mut items = parse_file(text, file).map_err(|e| broken(&e))?.items;
    match (items.pop(), items.pop()) {
        (Some(item), None) => Ok(in_library(item, module)),
        _ => Err(format!("the library does not have one item in `{text}`")),
    }
}

/// The declarations programs see. They are the same on every system: what differs
/// are functions no program can call.
pub(crate) fn signatures() -> Option<&'static Signatures> {
    library(Os::Windows).ok().map(|l| &l.sigs)
}

impl Library {
    /// The function with this full name, checked, so that its tree has all notes.
    pub(crate) fn function(&self, name: &str) -> Result<Option<&Node>, String> {
        let Some(function) = self.functions.get(name) else {
            return Ok(None);
        };
        let item = function
            .parsed
            .get_or_init(|| {
                let item = parse_one(function.text, function.file, function.module)?;
                move_down(&item, function.above);
                Ok(item)
            })
            .as_ref()
            .map_err(Clone::clone)?;
        // One thread at a time writes notes, and nobody reads them before.
        let mut checked = self
            .checked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !checked.contains(name) {
            check::ensure_typed(item, &self.sigs)?;
            checked.insert(name.to_string());
        }
        Ok(Some(item))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_name_is_declared_twice() {
        for os in [Os::Windows, Os::Linux] {
            let whole = project(os).expect("the library parses");
            let mut names: Vec<&str> = whole.items.iter().map(|i| i.val.as_str()).collect();
            names.sort_unstable();
            let twice: Vec<&[&str]> = names.windows(2).filter(|w| w[0] == w[1]).collect();
            assert!(twice.is_empty(), "{twice:?}");
        }
    }

    #[test]
    fn a_function_read_alone_is_the_one_in_its_file() {
        for os in [Os::Windows, Os::Linux] {
            let whole = project(os).expect("the library parses");
            let library = library(os).expect("the library loads");
            let mut functions = 0;
            for item in &whole.items {
                if item.kind == Kind::Fn {
                    let alone = library.function(&item.val).expect("it is correct");
                    let facts = |n: &Node| (n.hash(), n.line.get());
                    assert_eq!(alone.map(facts), Some(facts(item)), "{}", item.val);
                    functions += 1;
                }
            }
            assert_eq!(library.functions.len(), functions);
            let declared: Vec<Node> = sources(os)
                .flat_map(|(module, text)| split_items(text).into_iter().map(move |t| (module, t)))
                .map(|(module, (_, text))| {
                    parse_one(&declaration(text), 0, module).expect("parses")
                })
                .collect();
            assert_eq!(declared.len(), whole.items.len());
            for (alone, item) in declared.iter().zip(&whole.items) {
                let hashes = [alone, item].map(defs::signature_hash);
                assert_eq!(hashes[0], hashes[1], "{}", item.val);
            }
        }
    }
}
