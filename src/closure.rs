//! Finds everything a program needs besides its own plain functions: the parts of
//! the library it uses, functions with type parameters for the types they are used
//! with, and the functions the compiler writes for types.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::ast::Node;
use crate::codegen::FnCode;
use crate::defs::{written_type, Signatures};
use crate::instance::{Glue, Instance};
use crate::link::{Os, BEGIN, END, FAULT};
use crate::lower::{compile_instance, FindItem};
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

type Shared = Mutex<HashMap<(Os, Instance), Arc<FnCode>>>;

/// The instances that are the same in every program, compiled once per process.
fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(Mutex::default)
}

/// No type a person writes is made of this many types. One that is comes from a
/// function or a type that uses itself with ever larger types, without an end.
const MAX_TYPE_PARTS: usize = 200;

/// Below this many instances one thread does it all.
const PARALLEL_MIN: usize = 8;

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
) -> Result<Closed, String> {
    let mut seen: HashSet<Instance> = HashSet::new();
    let mut found = Vec::new();
    let mut wave: Vec<Instance> = roots
        .into_iter()
        .chain(ALWAYS)
        .filter(|i| seen.insert(*i))
        .collect();
    while !wave.is_empty() {
        let codes = compile_all(os, sigs, find, &wave, own, is_hot)?;
        let mut next: Vec<Instance> = Vec::new();
        for (instance, code) in wave.into_iter().zip(codes) {
            next.extend(code.needs.iter().copied().filter(|i| seen.insert(*i)));
            found.push((instance, code));
        }
        ends(&next)?;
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
    sigs: &Signatures,
    find: FindItem<'_>,
    wave: &[Instance],
    own: &mut Compiled,
    is_hot: bool,
) -> Result<Vec<Arc<FnCode>>, String> {
    let mut codes: Vec<Option<Arc<FnCode>>> = {
        let shared = shared().lock().unwrap_or_else(PoisonError::into_inner);
        wave.iter()
            .map(|i| match i.is_shared() {
                true => shared.get(&(os, *i)).cloned(),
                false => own.get(i).cloned(),
            })
            .collect()
    };
    let missing: Vec<usize> = (0..wave.len()).filter(|i| codes[*i].is_none()).collect();
    let compile = |i: &usize| compile_instance(wave[*i], os, sigs, find, is_hot).map(Arc::new);
    let made: Vec<Result<Arc<FnCode>, String>> = if missing.len() < PARALLEL_MIN {
        missing.iter().map(compile).collect()
    } else {
        par_map(&missing, compile)
    };
    let mut shared = shared().lock().unwrap_or_else(PoisonError::into_inner);
    for (i, code) in missing.into_iter().zip(made) {
        let code = code?;
        if wave[i].is_shared() {
            shared.insert((os, wave[i]), code.clone());
        } else {
            own.insert(wave[i], code.clone());
        }
        codes[i] = Some(code);
    }
    Ok(codes.into_iter().flatten().collect())
}
