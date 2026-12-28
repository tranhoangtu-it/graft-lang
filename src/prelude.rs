//! The library: Graft source that is part of the compiler. A function of it is
//! checked and compiled the first time a program needs it, and only the functions a
//! program needs are linked into it.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use crate::ast::Node;
use crate::check;
use crate::defs::{self, Signatures, LIBRARY, RESERVED_PREFIX};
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
    ("f64", include_str!("prelude/f64.gft")),
    ("f64", include_str!("prelude/math.gft")),
    ("option", include_str!("prelude/option.gft")),
    ("result", include_str!("prelude/result.gft")),
    ("vec", include_str!("prelude/vec.gft")),
    ("string", include_str!("prelude/string.gft")),
    ("map", include_str!("prelude/map.gft")),
];
const WINDOWS: &str = include_str!("prelude/windows.gft");
const LINUX: &str = include_str!("prelude/linux.gft");

/// The library for `os` as a project, to check or inspect.
pub fn project(os: Os) -> Result<Project, String> {
    let system = match os {
        Os::Windows => WINDOWS,
        Os::Linux => LINUX,
    };
    let mut files = Vec::new();
    let mut items = Vec::new();
    for (module, text) in SHARED.iter().copied().chain([("", system)]) {
        let parsed = parse_file(text, files.len() as u32)
            .map_err(|e| format!("the library does not parse: {e:?}"))?;
        for mut item in parsed.items {
            if !item.kind.is_type_item() && !item.val.starts_with(RESERVED_PREFIX) {
                item.val = match module {
                    "" => format!("{LIBRARY}::{}", item.val),
                    m => format!("{LIBRARY}::{m}::{}", item.val),
                };
            }
            items.push(item);
        }
        files.push(SourceFile::new(PATH, text));
    }
    Ok(Project { files, items })
}

/// The library for one system.
pub(crate) struct Library {
    items: HashMap<String, Node>,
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
        let items = project(os)?.items;
        Ok(Library {
            sigs: defs::library_signatures(&items),
            items: items.into_iter().map(|f| (f.val.clone(), f)).collect(),
            checked: Mutex::new(HashSet::new()),
        })
    };
    cell.get_or_init(load).as_ref().map_err(Clone::clone)
}

/// The declarations programs see. They are the same on every system: what differs
/// are functions no program can call.
pub(crate) fn signatures() -> Option<&'static Signatures> {
    library(Os::Windows).ok().map(|l| &l.sigs)
}

impl Library {
    /// The function with this full name, checked, so that its tree has all notes.
    pub(crate) fn function(&self, name: &str) -> Result<Option<&Node>, String> {
        let Some(item) = self.items.get(name) else {
            return Ok(None);
        };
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
