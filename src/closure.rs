//! Finds everything a program needs besides its own plain functions: the parts of
//! the library it uses, functions with type parameters for the types they are used
//! with, and the functions the compiler writes for types.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::ast::Node;
use crate::codegen::FnCode;
use crate::defs::{written_type, Signatures};
use crate::instance::{Glue, Instance};
use crate::link::{Os, BEGIN, END, FAULT, THREAD_MAIN};
use crate::lower::{compile_instance, FindItem, Mode};
use crate::par::par_map;
use crate::types::Ty;

/// What runs before and after the program, and when the system stops it.
pub(crate) const ALWAYS: [Instance; 3] = [
    Instance::Fn(BEGIN, &[]),
    Instance::Fn(FAULT, &[]),
    Instance::Fn(END, &[]),
];

/// Instances of one program that were compiled before, for one system.
pub type Compiled = HashMap<Instance, Arc<FnCode>>;

/// All instances a program needs, in the order of their names.
pub type Closed = Vec<(Instance, Arc<FnCode>)>;

/// By the system, whether the program has threads, and what it is.
type Shared = Mutex<HashMap<(Os, bool, Instance), Arc<FnCode>>>;

/// The instances that are the same in every program, compiled once per process.
fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(Mutex::default)
}

/// No type a person writes is made of this many types. One that is comes from a
/// function or a type that uses itself with ever larger types, without an end.
const MAX_TYPE_PARTS: usize = 200;

/// Below this many instances one thread does it all. Each takes less than a tenth of a
/// millisecond, and on a busy machine it takes many to wait for a thread that was just started.
const PARALLEL_MIN: usize = 256;

/// What a program starts with: the function itself, or for one that returns a
/// `result` a function around it that reports the error.
pub fn entry(function: &Node) -> Result<Option<Instance>, String> {
    match written_type(&function.kids[1]) {
        Ty::Named("result", [_, error]) => {
            let name = crate::types::intern(&function.val);
            Ok(Some(Instance::Glue(Glue::Start(name), *error)))
        }
        _ => Ok(None),
    }
}

/// Why something has no code, and what of the program asked for it.
pub struct Unmade {
    why: String,
    root: Option<Instance>,
}

impl Unmade {
    /// The reason, with the function among `functions` in which it comes up.
    pub fn among<'c>(self, functions: impl IntoIterator<Item = &'c FnCode>) -> String {
        let root = self.root;
        let asks = |f: &&FnCode| root.is_some_and(|r| f.needs.contains(&r));
        match functions.into_iter().find(asks) {
            Some(f) => format!(
                "{}; this comes up in `{}`, which starts in line {}",
                self.why, f.name, f.line
            ),
            None => self.why,
        }
    }
}

/// The code of all instances that `roots`, and what they need in turn, call for.
/// They are in the order of their names, so the same program always gives the same
/// executable. `own` keeps what belongs to this program only. `is_hot` is for a program that
/// gets other code while it runs.
pub fn close(
    os: Os,
    sigs: &Signatures,
    find: FindItem<'_>,
    roots: impl IntoIterator<Item = Instance>,
    own: &mut Compiled,
    is_hot: bool,
) -> Result<Closed, Unmade> {
    let mut seen: HashSet<Instance> = HashSet::new();
    let mut found: Vec<(Instance, Arc<FnCode>)> = Vec::new();
    let mut threads = false;
    let mut wave: Vec<Instance> = roots
        .into_iter()
        .chain(ALWAYS)
        .filter(|i| seen.insert(*i))
        .collect();
    while !wave.is_empty() {
        if !threads && wave.contains(&Instance::Fn(THREAD_MAIN, &[])) {
            // From here on it is a program with threads. What was compiled for one without
            // them is looked at again if it makes a difference there.
            threads = true;
            found.retain(|(instance, code): &(Instance, Arc<FnCode>)| {
                if code.knows_threads {
                    wave.push(*instance);
                }
                !code.knows_threads
            });
        }
        let mode = Mode { threads, is_hot };
        let codes = compile_all(os, mode, sigs, find, &wave, own).map_err(|(at, why)| {
            // Up to what the program itself asked for.
            let mut root = at;
            let asks = |root: Instance| found.iter().find(|(_, c)| c.needs.contains(&root));
            for _ in 0..found.len() {
                match asks(root) {
                    Some((by, _)) => root = *by,
                    None => break,
                }
            }
            Unmade {
                why,
                root: Some(root),
            }
        })?;
        let mut next: Vec<Instance> = Vec::new();
        for (instance, code) in wave.into_iter().zip(codes) {
            next.extend(code.needs.iter().copied().filter(|i| seen.insert(*i)));
            found.push((instance, code));
        }
        ends(&next).map_err(|why| Unmade { why, root: None })?;
        wave = next;
    }
    found.sort_unstable_by(|a, b| a.1.name.cmp(&b.1.name));
    Ok(found)
}

/// Refuses a program that needs more and more functions, for ever larger types.
pub(crate) fn ends(next: &[Instance]) -> Result<(), String> {
    match next.iter().find(|i| i.is_larger_than(MAX_TYPE_PARTS)) {
        Some(endless) => Err(too_large(*endless)),
        None => Ok(()),
    }
}

fn too_large(instance: Instance) -> String {
    let (what, name) = match instance {
        Instance::Fn(name, _) => ("function", name),
        Instance::Table(name, _) => ("constant", name),
        Instance::Glue(_, ty) | Instance::Object(ty, _) => {
            let mut name = "vec";
            ty.any(&mut |t| match t {
                Ty::Named(n, _) => {
                    name = n;
                    !matches!(n, "map" | "option" | "result")
                }
                _ => false,
            });
            ("type", name)
        }
    };
    format!(
        "the {what} `{name}` is needed with ever larger types, without an end: something in the program uses itself with a type built from its own type parameter"
    )
}

fn compile_all(
    os: Os,
    mode: Mode,
    sigs: &Signatures,
    find: FindItem<'_>,
    wave: &[Instance],
    own: &mut Compiled,
) -> Result<Vec<Arc<FnCode>>, (Instance, String)> {
    let mut codes: Vec<Option<Arc<FnCode>>> = {
        let shared = shared().lock().unwrap_or_else(PoisonError::into_inner);
        wave.iter()
            .map(|i| match i.is_shared() {
                true => shared.get(&(os, mode.threads, *i)).cloned(),
                false => own.get(i).cloned(),
            })
            .collect()
    };
    let missing: Vec<usize> = (0..wave.len()).filter(|i| codes[*i].is_none()).collect();
    let compile = |i: &usize| compile_instance(wave[*i], os, mode, sigs, find).map(Arc::new);
    let made: Vec<Result<Arc<FnCode>, String>> = if missing.len() < PARALLEL_MIN {
        missing.iter().map(compile).collect()
    } else {
        par_map(&missing, compile)
    };
    let mut shared = shared().lock().unwrap_or_else(PoisonError::into_inner);
    for (i, code) in missing.into_iter().zip(made) {
        let code = code.map_err(|why| (wave[i], why))?;
        if wave[i].is_shared() {
            shared.insert((os, mode.threads, wave[i]), code.clone());
            if !code.knows_threads {
                shared.insert((os, !mode.threads, wave[i]), code.clone());
            }
        } else if code.knows_threads {
            // It would be kept for a later version of the program, with or without threads.
            let why = format!("internal error: `{}` depends on threads", code.name);
            return Err((wave[i], why));
        } else {
            own.insert(wave[i], code.clone());
        }
        codes[i] = Some(code);
    }
    Ok(codes.into_iter().flatten().collect())
}
