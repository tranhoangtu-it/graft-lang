//! The library: Graft source that is part of the compiler. A function of it is
//! checked and compiled the first time a program needs it, and only the functions a
//! program needs are linked into it.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use crate::ast::Node;
use crate::check;
use crate::defs::{self, Signatures, Unread, LIBRARY, RESERVED_PREFIX};
use crate::lexer::SyntaxError;
use crate::link::{foreign_symbol, Os};
use crate::parser::parse_library;
use crate::project::{Project, SourceFile};
use crate::types::{guarded_type, Whole};

/// The path the diagnostics of the library carry.
pub const PATH: &str = "<library>";

/// The files of the library: the module below `std` their functions are in, and
/// the source. Types and names starting with `__` are in no module.
const SHARED: &[(&str, &str)] = &[
    ("", include_str!("prelude/core.gft")),
    ("", include_str!("prelude/error.gft")),
    ("error", include_str!("prelude/any_error.gft")),
    ("", include_str!("prelude/heap.gft")),
    ("", include_str!("prelude/output.gft")),
    ("", include_str!("prelude/spread.gft")),
    ("", include_str!("prelude/number.gft")),
    ("", include_str!("prelude/io.gft")),
    ("i64", include_str!("prelude/i64.gft")),
    ("char", include_str!("prelude/char.gft")),
    ("char", include_str!("prelude/char_more.gft")),
    ("i64", include_str!("prelude/i64_more.gft")),
    ("bool", include_str!("prelude/bool.gft")),
    ("f64", include_str!("prelude/f64.gft")),
    ("f64", include_str!("prelude/math.gft")),
    ("f64", include_str!("prelude/pow.gft")),
    ("f32", include_str!("prelude/f32.gft")),
    ("Ordering", include_str!("prelude/ordering.gft")),
    ("option", include_str!("prelude/option.gft")),
    ("result", include_str!("prelude/result.gft")),
    ("vec", include_str!("prelude/vec.gft")),
    ("vec", include_str!("prelude/vec_more.gft")),
    ("iter", include_str!("prelude/iter.gft")),
    ("string", include_str!("prelude/string.gft")),
    ("string", include_str!("prelude/string_more.gft")),
    ("string", include_str!("prelude/string_patterns.gft")),
    ("string", include_str!("prelude/unicode.gft")),
    ("string", include_str!("prelude/unicode_more.gft")),
    ("map", include_str!("prelude/map.gft")),
    ("range", include_str!("prelude/range.gft")),
    ("set", include_str!("prelude/set.gft")),
    ("deque", include_str!("prelude/deque.gft")),
    ("deque", include_str!("prelude/deque_more.gft")),
    ("heap", include_str!("prelude/priority.gft")),
    ("BinaryHeap", include_str!("prelude/binary_heap.gft")),
    ("BTreeMap", include_str!("prelude/btree_map.gft")),
    ("BTreeSet", include_str!("prelude/btree_set.gft")),
    ("big", include_str!("prelude/big.gft")),
    ("u64", include_str!("prelude/u64.gft")),
    ("u64", include_str!("prelude/u64_signed.gft")),
    ("u128", include_str!("prelude/u128.gft")),
    ("i128", include_str!("prelude/i128.gft")),
    ("u32", U32),
    ("Stdin", include_str!("prelude/stdin.gft")),
    ("Stdout", include_str!("prelude/stdout.gft")),
    ("", include_str!("prelude/threads.gft")),
    ("vec", include_str!("prelude/par.gft")),
    ("thread", include_str!("prelude/thread.gft")),
    ("joiner", include_str!("prelude/joiner.gft")),
    ("scope", include_str!("prelude/scope.gft")),
    ("arc", include_str!("prelude/arc.gft")),
    ("weak", include_str!("prelude/weak.gft")),
    ("mutex", include_str!("prelude/mutex.gft")),
    ("poisoned", include_str!("prelude/poisoned.gft")),
    ("rwlock", include_str!("prelude/rwlock.gft")),
    ("refcell", include_str!("prelude/refcell.gft")),
    ("cell", include_str!("prelude/cell.gft")),
    ("condvar", include_str!("prelude/condvar.gft")),
    ("barrier", include_str!("prelude/barrier.gft")),
    ("atomic", include_str!("prelude/atomic.gft")),
    ("once_lock", include_str!("prelude/once_lock.gft")),
    ("mpsc", include_str!("prelude/mpsc.gft")),
    ("sender", include_str!("prelude/sender.gft")),
    ("receiver", include_str!("prelude/receiver.gft")),
    ("", include_str!("prelude/process.gft")),
    ("", include_str!("prelude/time.gft")),
    ("", include_str!("prelude/files.gft")),
    ("", include_str!("prelude/json.gft")),
    ("Value", include_str!("prelude/json_value.gft")),
    ("", include_str!("prelude/net.gft")),
    ("SocketAddr", include_str!("prelude/socket_addr.gft")),
    ("IpAddr", include_str!("prelude/ip_addr.gft")),
    ("TcpListener", include_str!("prelude/tcp_listener.gft")),
    ("TcpStream", include_str!("prelude/tcp_stream.gft")),
    ("UdpSocket", include_str!("prelude/udp_socket.gft")),
    ("", include_str!("prelude/http.gft")),
    ("", include_str!("prelude/http_server.gft")),
    ("", include_str!("prelude/http_client.gft")),
    ("HttpRequest", include_str!("prelude/http_request.gft")),
    ("HttpResponse", include_str!("prelude/http_response.gft")),
    ("string", include_str!("prelude/utf8.gft")),
    ("", include_str!("prelude/io_traits.gft")),
    ("", include_str!("prelude/cursor.gft")),
    ("Write", include_str!("prelude/writing.gft")),
    ("Read", include_str!("prelude/reading.gft")),
];
const U32: &str = include_str!("prelude/u32.gft");
const WINDOWS: &str = include_str!("prelude/windows.gft");
const LINUX: &str = include_str!("prelude/linux.gft");
const WINDOWS_MORE: &str = include_str!("prelude/system_windows.gft");
const LINUX_MORE: &str = include_str!("prelude/system_linux.gft");
const NET_WINDOWS: &str = include_str!("prelude/net_windows.gft");
const NET_LINUX: &str = include_str!("prelude/net_linux.gft");
const HTTPS_WINDOWS: &str = include_str!("prelude/https_windows.gft");

/// The functions of the short whole numbers, which are those of `u32` with other bounds.
fn short_numbers() -> &'static [(&'static str, &'static str)] {
    static FILES: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    FILES.get_or_init(|| {
        let kinds = [Whole::U8, Whole::U16, Whole::I8, Whole::I16, Whole::I32];
        let of_kind = |kind: Whole| {
            let half = 1i64 << (kind.bits() - 1);
            let (least, greatest) = match kind.is_signed() {
                true => (-half, half - 1),
                false => (0, 2 * half - 1),
            };
            let text = U32
                .replace("MIN: u32 = 0;", &format!("MIN: u32 = {least};"))
                .replace("4294967295", &greatest.to_string())
                .replace("BITS: i64 = 32", &format!("BITS: i64 = {}", kind.bits()))
                .replace("u32", kind.name());
            (kind.name(), &*Box::leak(text.into_boxed_str()))
        };
        kinds.into_iter().map(of_kind).collect()
    })
}

/// The files of the library for one system, in order.
fn sources(os: Os) -> impl Iterator<Item = (&'static str, &'static str)> {
    let system = match os {
        Os::Windows => vec![WINDOWS, WINDOWS_MORE, NET_WINDOWS, HTTPS_WINDOWS],
        Os::Linux => vec![LINUX, LINUX_MORE, NET_LINUX],
    };
    let shared = SHARED.iter().chain(short_numbers()).copied();
    shared.chain(system.into_iter().map(|text| ("", text)))
}

/// Gives an item of the library its full name.
fn in_library(mut item: Node, module: &str) -> Node {
    if item.kind == crate::ast::Kind::Trait {
        if !item.val.starts_with(RESERVED_PREFIX) {
            item.val = format!("io::{}", item.val);
        }
    } else if !item.kind.is_type_item() {
        item.val = full_name(&item.val, module);
    } else if let Some(full) = guarded_type(&item.val) {
        item.val = full.to_string();
    }
    item
}

/// The library for `os` as a project, to check or inspect.
pub fn project(os: Os) -> Result<Project, String> {
    let mut files = Vec::new();
    let mut items = Vec::new();
    for (module, text) in sources(os) {
        let parsed = parse_library(text, files.len() as u32).map_err(|e| broken(&e))?;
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
        // Most lines are inside of an item or are comments, which neither starts nor ends one.
        if let [b' ' | b'/' | b'\n' | b'\r', ..] = line.as_bytes() {
            at += line.len();
            continue;
        }
        let text = line.trim_end();
        let begins = ["fn ", "struct ", "enum ", "const ", "trait "]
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

/// The full name of a function of the library, by its text.
fn name_of(text: &str, module: &str) -> Option<String> {
    let rest = text.strip_prefix("fn ")?;
    let name = &rest[..rest.find(['(', '<'])?];
    Some(full_name(name, module))
}

fn full_name(name: &str, module: &str) -> String {
    if name.starts_with(RESERVED_PREFIX) {
        return name.to_string();
    }
    // Without `format!`: this is done for every function of the library in every run.
    let mut full = String::with_capacity(LIBRARY.len() + module.len() + name.len() + 4);
    for part in [LIBRARY, module, name] {
        if !part.is_empty() {
            if !full.is_empty() {
                full.push_str("::");
            }
            full.push_str(part);
        }
    }
    full
}

/// The symbols of all functions of other libraries that the library calls, for a program that
/// can get any of its code while it runs.
pub(crate) fn foreign(os: Os) -> Vec<String> {
    const CALL: &str = "__foreign(\"";
    let names = |text: &'static str| {
        text.split(CALL).skip(1).filter_map(|rest| {
            let mut parts = rest.split('"');
            Some(foreign_symbol(parts.next()?, parts.nth(1)?))
        })
    };
    let mut all: Vec<String> = sources(os).flat_map(|(_, text)| names(text)).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The library for one system.
pub(crate) struct Library {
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
        // Room for all, so that the table is not made anew while it fills.
        let mut unread = HashMap::with_capacity(2700);
        for (file, (module, source)) in sources(os).enumerate() {
            for (above, text) in split_items(source) {
                match name_of(text, module) {
                    Some(name) => {
                        unread.insert(name, Unread::new(module, file as u32, above, text));
                    }
                    None => declared.push(parse_one(text, file as u32, module)?),
                }
            }
        }
        let mut sigs = defs::library_signatures(&declared);
        sigs.set_unread(unread);
        Ok(Library {
            sigs,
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
    let mut items = parse_library(text, file).map_err(|e| broken(&e))?.items;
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
        let Some(function) = self.sigs.unread.get(name) else {
            return Ok(None);
        };
        let read = || {
            let item = parse_one(function.text, function.file, function.module)?;
            move_down(&item, function.above);
            Ok(item)
        };
        let parsed = function.parsed.get_or_init(|| Box::new(read()));
        let item = (**parsed).as_ref().map_err(Clone::clone)?;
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
    use crate::ast::Kind;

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
                    let alone = library.function(&item.val);
                    let alone = alone.unwrap_or_else(|why| panic!("{}: {why}", item.val));
                    let facts = |n: &Node| (n.hash(), n.line.get());
                    assert_eq!(alone.map(facts), Some(facts(item)), "{}", item.val);
                    functions += 1;
                }
            }
            assert_eq!(library.sigs.unread.len(), functions);
            // What is read of a function before it is called says the same of its types.
            for item in whole.items.iter().filter(|i| i.kind == Kind::Fn) {
                let unread = &library.sigs.unread[&item.val];
                let declared = unread.declaration();
                // `ParseIntError::to_string` says itself where it belongs.
                let own = format!("fn {}::", unread.module);
                let module = match declared.starts_with(&own) {
                    true => "",
                    false => unread.module,
                };
                let alone = parse_one(&declared, 0, module).expect("it parses");
                let hashes = [&alone, item].map(defs::signature_hash);
                assert_eq!(hashes[0], hashes[1], "{}", item.val);
            }
        }
    }
}
