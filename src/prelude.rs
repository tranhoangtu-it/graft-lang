//! The runtime: Graft source that is part of the compiler. A function of it is
//! checked and compiled the first time a program needs it, once per process, and
//! only the functions a program needs are linked into it.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

use crate::ast::Node;
use crate::check::{self, Signatures};
use crate::codegen::FnCode;
use crate::link::Os;
use crate::lower::compile_item;
use crate::parser::parse_file;
use crate::project::{Project, SourceFile};

/// The path the runtime's diagnostics carry. A project whose first file has this
/// path may use the `__` builtins and define `__` functions; no user file can.
pub const PATH: &str = "<prelude>";

const SHARED: [&str; 2] = [
    include_str!("prelude/heap.gft"),
    include_str!("prelude/output.gft"),
];
const WINDOWS: &str = include_str!("prelude/windows.gft");
const LINUX: &str = include_str!("prelude/linux.gft");

/// The runtime for `os` as a project, to check or inspect.
pub fn project(os: Os) -> Result<Project, String> {
    let system = match os {
        Os::Windows => WINDOWS,
        Os::Linux => LINUX,
    };
    let mut files = Vec::new();
    let mut items = Vec::new();
    for text in SHARED.into_iter().chain([system]) {
        let parsed = parse_file(text, files.len() as u32)
            .map_err(|e| format!("the prelude does not parse: {e:?}"))?;
        items.extend(parsed.items);
        files.push(SourceFile {
            path: PATH.to_string(),
            text: text.to_string(),
        });
    }
    Ok(Project { files, items })
}

struct Prelude {
    items: HashMap<String, Node>,
    sigs: Signatures,
    compiled: Mutex<HashMap<String, Arc<FnCode>>>,
}

fn prelude(os: Os) -> Result<&'static Prelude, String> {
    static WINDOWS: OnceLock<Result<Prelude, String>> = OnceLock::new();
    static LINUX: OnceLock<Result<Prelude, String>> = OnceLock::new();
    let cell = match os {
        Os::Windows => &WINDOWS,
        Os::Linux => &LINUX,
    };
    let load = || {
        let items = project(os)?.items;
        Ok(Prelude {
            sigs: check::runtime_signatures(&items),
            items: items.into_iter().map(|f| (f.val.clone(), f)).collect(),
            compiled: Mutex::new(HashMap::new()),
        })
    };
    cell.get_or_init(load).as_ref().map_err(Clone::clone)
}

impl Prelude {
    fn function(&self, symbol: &str) -> Result<Arc<FnCode>, String> {
        let known = |compiled: &HashMap<String, Arc<FnCode>>| compiled.get(symbol).cloned();
        let lock = || {
            self.compiled
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        };
        if let Some(code) = known(&lock()) {
            return Ok(code);
        }
        let item = self
            .items
            .get(symbol)
            .ok_or_else(|| format!("undefined function `{symbol}`"))?;
        let code = compile_item(item, &self.sigs)?
            .map(Arc::new)
            .ok_or_else(|| format!("`{symbol}` is not a function"))?;
        lock().insert(symbol.to_string(), Arc::clone(&code));
        Ok(code)
    }
}

/// The runtime functions `roots` names, and everything those need in turn.
pub(crate) fn closure<'a>(
    os: Os,
    roots: impl Iterator<Item = &'a str>,
) -> Result<Vec<Arc<FnCode>>, String> {
    let prelude = prelude(os)?;
    let mut seen: HashSet<String> = HashSet::new();
    let mut found: Vec<Arc<FnCode>> = Vec::new();
    for symbol in roots {
        if !seen.contains(symbol) {
            seen.insert(symbol.to_string());
            found.push(prelude.function(symbol)?);
        }
    }
    let mut next = 0;
    while next < found.len() {
        let code = Arc::clone(&found[next]);
        for symbol in &code.needs {
            if seen.insert(symbol.clone()) {
                found.push(prelude.function(symbol)?);
            }
        }
        next += 1;
    }
    Ok(found)
}
