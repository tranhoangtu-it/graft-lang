//! The library: Graft source that is part of the compiler. A function of it is
//! checked and compiled the first time a program needs it, and only the functions a
//! program needs are linked into it.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use crate::ast::Node;
use crate::check;
use crate::defs::{self, Signatures, Unread, UnreadConst, LIBRARY, RESERVED_PREFIX};
use crate::lexer::SyntaxError;
use crate::link::{foreign_symbol, Os};
use crate::parser::parse_library;
use crate::project::{Project, SourceFile};
use crate::types::{guarded_type, Whole};

pub(crate) use catalog::Catalog;

mod catalog;

/// The path the diagnostics of the library carry.
pub const PATH: &str = "<library>";

/// The files of the library: the module below `std` their functions are in, and
/// the source. Types and names starting with `__` are in no module.
const SHARED: &[(&str, &str)] = &[
    ("", include_str!("prelude/core.gft")),
    ("", include_str!("prelude/error.gft")),
    ("error", include_str!("prelude/any_error.gft")),
    ("", include_str!("prelude/io_error.gft")),
    ("", include_str!("prelude/heap.gft")),
    ("", include_str!("prelude/output.gft")),
    ("", include_str!("prelude/spread.gft")),
    ("", include_str!("prelude/asked.gft")),
    ("", include_str!("prelude/debug.gft")),
    ("", include_str!("prelude/number.gft")),
    ("", include_str!("prelude/io.gft")),
    ("i64", include_str!("prelude/i64.gft")),
    ("char", include_str!("prelude/char.gft")),
    ("char", include_str!("prelude/char_more.gft")),
    ("i64", include_str!("prelude/i64_more.gft")),
    ("bool", include_str!("prelude/bool.gft")),
    ("f64", include_str!("prelude/f64.gft")),
    ("f64", include_str!("prelude/f64_more.gft")),
    ("f64", include_str!("prelude/math.gft")),
    ("f64", include_str!("prelude/pow.gft")),
    ("f64", include_str!("prelude/hyperbolic.gft")),
    ("f32", include_str!("prelude/f32.gft")),
    ("Ordering", include_str!("prelude/ordering.gft")),
    ("", include_str!("prelude/any.gft")),
    ("ControlFlow", include_str!("prelude/control_flow.gft")),
    ("option", include_str!("prelude/option.gft")),
    ("result", include_str!("prelude/result.gft")),
    ("vec", include_str!("prelude/vec.gft")),
    ("vec", include_str!("prelude/vec_more.gft")),
    ("iter", include_str!("prelude/iter.gft")),
    ("", include_str!("prelude/one_by_one.gft")),
    ("string", include_str!("prelude/string.gft")),
    ("string", include_str!("prelude/string_more.gft")),
    ("string", include_str!("prelude/padding.gft")),
    ("string", include_str!("prelude/string_patterns.gft")),
    ("string", include_str!("prelude/unicode.gft")),
    ("string", include_str!("prelude/unicode_more.gft")),
    ("map", include_str!("prelude/map.gft")),
    ("", include_str!("prelude/entry.gft")),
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
    ("vec", include_str!("prelude/slices.gft")),
    ("thread", include_str!("prelude/thread.gft")),
    ("joiner", include_str!("prelude/joiner.gft")),
    ("scope", include_str!("prelude/scope.gft")),
    ("arc", include_str!("prelude/arc.gft")),
    ("weak", include_str!("prelude/weak.gft")),
    ("", include_str!("prelude/views.gft")),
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
    ("", include_str!("prelude/ipv4_addr.gft")),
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
    ("", include_str!("prelude/hasher.gft")),
    ("", include_str!("prelude/bounds.gft")),
    ("Write", include_str!("prelude/writing.gft")),
    ("Read", include_str!("prelude/reading.gft")),
];
const U32: &str = include_str!("prelude/u32.gft");
/// What only the short numbers with a sign have.
const SIGNED: &str = include_str!("prelude/signed.gft");
const WINDOWS: &str = include_str!("prelude/windows.gft");
const LINUX: &str = include_str!("prelude/linux.gft");
const WINDOWS_MORE: &str = include_str!("prelude/system_windows.gft");
const LINUX_MORE: &str = include_str!("prelude/system_linux.gft");
const NET_WINDOWS: &str = include_str!("prelude/net_windows.gft");
const NET_LINUX: &str = include_str!("prelude/net_linux.gft");
const HTTPS_WINDOWS: &str = include_str!("prelude/https_windows.gft");

/// The short whole numbers, whose functions are those of `u32` with other bounds.
const SHORT: [Whole; 5] = [Whole::U8, Whole::U16, Whole::I8, Whole::I16, Whole::I32];

/// The files for the short numbers, each with the kind of number it is for.
fn files_of_kinds() -> impl Iterator<Item = (&'static str, Whole)> {
    let of_all = SHORT.into_iter().map(|kind| (U32, kind));
    let signed = SHORT.into_iter().filter(|kind| kind.is_signed());
    of_all.chain(signed.map(|kind| (SIGNED, kind)))
}

/// Text of the file for `u32` as it is for another kind of short number.
pub(crate) fn of_kind(text: &str, kind: Whole) -> String {
    let half = 1i64 << (kind.bits() - 1);
    let (least, greatest) = match kind.is_signed() {
        true => (-half, half - 1),
        false => (0, 2 * half - 1),
    };
    text.replace("MIN: u32 = 0;", &format!("MIN: u32 = {least};"))
        .replace("4294967295", &greatest.to_string())
        .replace("u32", kind.name())
        .replace("unsigned_of_i", "u")
        // How many bits there are is a `u32` for each of them.
        .replace(
            &format!("BITS: {} = 32;", kind.name()),
            &format!("BITS: u32 = {};", kind.bits()),
        )
}

fn short_numbers() -> &'static [(&'static str, &'static str)] {
    static FILES: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    FILES.get_or_init(|| {
        let file = |(text, kind): (&str, Whole)| {
            let text: &'static str = Box::leak(of_kind(text, kind).into_boxed_str());
            (kind.name(), text)
        };
        files_of_kinds().map(file).collect()
    })
}

/// The files that are there for one system only.
fn of_system(os: Os) -> &'static [&'static str] {
    match os {
        Os::Windows => &[WINDOWS, WINDOWS_MORE, NET_WINDOWS, HTTPS_WINDOWS],
        Os::Linux => &[LINUX, LINUX_MORE, NET_LINUX],
    }
}

/// The files of the library for one system, in order.
fn sources(os: Os) -> impl Iterator<Item = (&'static str, &'static str)> {
    let shared = SHARED.iter().chain(short_numbers()).copied();
    shared.chain(of_system(os).iter().map(|text| ("", *text)))
}

/// The same files as they lie in the compiler: for each kind of short number the text for
/// `u32`, and the kind.
fn lying(os: Os) -> impl Iterator<Item = (&'static str, &'static str, Option<Whole>)> {
    let shared = SHARED.iter().map(|(module, text)| (*module, *text, None));
    let short = files_of_kinds().map(|(text, kind)| (kind.name(), text, Some(kind)));
    let system = of_system(os).iter().map(|text| ("", *text, None));
    shared.chain(short).chain(system)
}

/// Gives an item of the library its full name.
fn in_library(mut item: Node, module: &str) -> Node {
    if item.kind == crate::ast::Kind::Trait {
        if !item.val.starts_with(RESERVED_PREFIX) && item.val != "Any" {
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
    let mut items = Vec::with_capacity(64);
    let mut start = None;
    for_lines(file.as_bytes(), |above, at| {
        let rest = &file[at..];
        let end = rest.find('\n').map_or(rest.len(), |end| end + 1);
        let text = rest[..end].trim_end();
        let begins = ["fn ", "struct ", "enum ", "const ", "trait "]
            .iter()
            .any(|word| text.starts_with(word));
        if begins {
            start = Some((above, at));
        }
        let ends = match text.as_bytes() {
            [b'}' | b']', ..] => true,
            _ => begins && text.ends_with([';', '}']),
        };
        if let (true, Some((above, from))) = (ends && !text.ends_with('{'), start) {
            items.push((above, &file[from..at + end]));
            start = None;
        }
    });
    items
}

/// Calls `f` for every line that starts with something else than white space or a comment,
/// with the number of lines before it and where it starts. The others, which are most, are
/// inside of an item. This goes through all of the library in every run, so it looks at
/// eight bytes at a time.
fn for_lines(text: &[u8], mut f: impl FnMut(u32, usize)) {
    const EACH: u64 = u64::from_ne_bytes([1; 8]);
    const LOW: u64 = EACH * 0x7f;
    let is_outside = |at: usize| !matches!(text.get(at), None | Some(b' ' | b'/' | b'\n' | b'\r'));
    let mut above = 0;
    if is_outside(0) {
        f(0, 0);
    }
    let mut see = |at: usize| {
        above += 1;
        if is_outside(at + 1) {
            f(above, at + 1);
        }
    };
    let (parts, rest) = text.as_chunks::<8>();
    for (i, part) in parts.iter().enumerate() {
        let other = u64::from_le_bytes(*part) ^ (EACH * u64::from(b'\n'));
        // The highest bit of each byte that is a line end.
        let mut found = !(((other & LOW) + LOW) | other | LOW);
        while found != 0 {
            see(i * 8 + found.trailing_zeros() as usize / 8);
            found &= found - 1;
        }
    }
    for (i, _) in rest.iter().enumerate().filter(|(_, b)| **b == b'\n') {
        see(text.len() - rest.len() + i);
    }
}

fn full_name(name: &str, module: &str) -> String {
    match module {
        _ if name.starts_with(RESERVED_PREFIX) => name.to_string(),
        "" => format!("{LIBRARY}::{name}"),
        module => format!("{LIBRARY}::{module}::{name}"),
    }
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
        // Room for all, so that nothing is moved while it fills.
        let mut unread = Catalog::with_room(3200);
        let mut consts = HashMap::new();
        for (file, (module, source, kind)) in (0..).zip(lying(os)) {
            for (above, text) in split_items(source) {
                if let Some(function) = Unread::new(module, file, above, text, kind) {
                    unread.add(function);
                } else if let Some(name) = UnreadConst::name(text) {
                    let constant = UnreadConst::new(file, text, kind);
                    consts.insert(full_name(name, module), constant);
                } else {
                    declared.push(parse_one(text, file, module)?);
                }
            }
        }
        let mut sigs = defs::library_signatures(&declared);
        sigs.set_unread(unread, consts);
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
            let item = parse_one(&function.text(), function.file, function.module)?;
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
    fn a_constant_read_alone_is_the_one_in_its_file() {
        for os in [Os::Windows, Os::Linux] {
            let whole = project(os).expect("the library parses");
            let of_file = defs::library_signatures(&whole.items);
            let library = library(os).expect("the library loads");
            let named: Vec<&str> = library.sigs.constant_names("");
            let consts = whole.items.iter().filter(|i| i.kind == Kind::Const);
            let mut count = 0;
            for item in consts {
                let alone = library.sigs.constant(&item.val).expect("it is there");
                let meant = of_file.constant(&item.val).expect("it is there");
                let same = (alone.ty, alone.value.hash()) == (meant.ty, meant.value.hash());
                assert!(same, "{}", item.val);
                count += 1;
            }
            assert_eq!(named.len(), count);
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
            assert_eq!(library.sigs.unread.names().len(), functions);
            // What is read of a function before it is called says the same of its types.
            for item in whole.items.iter().filter(|i| i.kind == Kind::Fn) {
                let unread = library.sigs.unread.get(&item.val).expect("it is there");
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
