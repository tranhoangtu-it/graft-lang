//! From checked items to an executable.

use std::collections::{HashMap, HashSet};

use crate::ast::{Kind, Node};
use crate::check;
use crate::closure::{self, Closed, Compiled};
use crate::codegen::FnCode;
use crate::defs::{is_generic, Signatures};
use crate::instance::{Glue, Instance};
use crate::link::{self, Os, Placed, Program};
use crate::lower;
use crate::types::{Ty, BUILTIN_TYPES};

/// All the code of one program.
pub struct Compilation {
    os: Os,
    functions: Vec<FnCode>,
    instances: Closed,
    entry: String,
}

/// Compiles the program that starts with the function called `entry`. The items must
/// be ones the checker finds nothing wrong with.
pub fn compile(
    os: Os,
    items: &[Node],
    sigs: &Signatures,
    entry: &str,
) -> Result<Compilation, String> {
    compile_with(os, items, sigs, entry, None)
}

/// The same for a program that gets other code while it runs, see `hot.rs`.
pub(crate) fn compile_hot(
    os: Os,
    items: &[Node],
    sigs: &Signatures,
    entry: &str,
) -> Result<Compilation, String> {
    let first = Instance::Fn(link::HOT_MAP, &[]);
    compile_with(os, items, sigs, entry, Some(first))
}

fn compile_with(
    os: Os,
    items: &[Node],
    sigs: &Signatures,
    entry: &str,
    more: Option<Instance>,
) -> Result<Compilation, String> {
    let start = items
        .iter()
        .find(|i| i.val == entry)
        .ok_or_else(|| format!("internal error: no function `{entry}`"))?;
    let start = closure::entry(start)?;
    let functions = lower::compile_items(items, sigs)?;
    let generic: HashMap<&str, &Node> = items
        .iter()
        .filter(|i| is_generic(i))
        .map(|i| (i.val.as_str(), i))
        .collect();
    // Threads that compile one of them for several types only read its tree.
    for f in generic.values().filter(|i| i.kind == Kind::Fn) {
        check::ensure_typed(f, sigs)?;
    }
    let needed = functions.iter().flat_map(|c| c.needs.iter().copied());
    let instances = closure::close(
        os,
        sigs,
        &|name| generic.get(name).copied(),
        needed.chain(start).chain(more),
        &mut Compiled::default(),
    )?;
    Ok(Compilation {
        os,
        functions,
        instances,
        entry: start.map_or_else(|| entry.to_string(), Instance::symbol),
    })
}

impl Compilation {
    /// The code of every function, in the order in which it is linked.
    pub(crate) fn codes(&self) -> impl Iterator<Item = &FnCode> {
        let instances = self.instances.iter().map(|(_, code)| code.as_ref());
        self.functions.iter().chain(instances)
    }

    /// What each of them is handed and gives, down to the fields of the types in that, in
    /// the same order. Two functions of one name with the same text can stand for each other.
    pub(crate) fn interfaces(&self, sigs: &Signatures) -> Vec<String> {
        let own = self.functions.iter().map(|f| {
            let name = crate::types::intern(&f.name);
            interface(Instance::Fn(name, &[]), sigs)
        });
        let instances = self.instances.iter().map(|(i, _)| interface(*i, sigs));
        own.chain(instances).collect()
    }

    /// The executable. `files` are the names runtime errors show.
    pub fn link(&self, files: Vec<String>) -> Result<Vec<u8>, String> {
        link::link(self.os, &self.program(files))
    }

    /// What there is to link.
    pub fn program(&self, files: Vec<String>) -> Program<'_> {
        let instances = self.instances.iter().map(|(_, code)| code.as_ref());
        Program {
            files,
            functions: self
                .functions
                .iter()
                .chain(instances)
                .map(Placed::new)
                .collect(),
            entry: self.entry.clone(),
        }
    }
}

/// What a function is handed and gives, with everything the types of the program in that
/// are made of.
fn interface(instance: Instance, sigs: &Signatures) -> String {
    let mut types: Vec<Ty> = match instance {
        Instance::Fn(name, args) => match sigs.function(name) {
            Some(sig) => {
                let all = sig.params.iter().chain([&sig.ret]);
                all.map(|t| t.subst(&sig.generics, args)).collect()
            }
            None => args.to_vec(),
        },
        Instance::Glue(Glue::Taken(name), ty) => {
            let sig = sigs.function(name);
            let all = sig.iter().flat_map(|s| s.params.iter().chain([&s.ret]));
            [ty].into_iter().chain(all.copied()).collect()
        }
        Instance::Glue(_, ty) => vec![ty],
        Instance::Table(..) => Vec::new(),
        Instance::Object(ty, of) => vec![ty, of],
    };
    let mut text: Vec<String> = types.iter().map(|t| t.name()).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut types_of_traits: Vec<Ty> = Vec::new();
    while let Some(ty) = types.pop() {
        ty.any(&mut |part| {
            if let Ty::Dyn(name, _) = part {
                // A table has the functions of the trait in their order.
                if seen.insert(name) {
                    text.extend(sigs.lineage(part).iter().map(|t| t.name()));
                    for (of, m) in sigs.dispatched(part) {
                        let types: Vec<Ty> =
                            m.sig.params.iter().chain([&m.sig.ret]).copied().collect();
                        let names: Vec<String> = types.iter().map(|t| t.name()).collect();
                        text.push(format!("{}.{} {}", of.name(), m.name, names.join(" ")));
                        types_of_traits.extend(types);
                    }
                }
            }
            if let Ty::Named(name, _) = part {
                let is_own = !BUILTIN_TYPES.contains(&name) && seen.insert(name);
                if let Some(def) = is_own.then(|| sigs.type_def(name)).flatten() {
                    for m in &def.members {
                        let slots: Vec<String> = m.slots.iter().map(|s| s.ty.name()).collect();
                        text.push(format!("{name}.{} {}", m.name, slots.join(" ")));
                        types.extend(m.slots.iter().map(|s| s.ty));
                    }
                }
            }
            false
        });
        types.append(&mut types_of_traits);
    }
    text.join(";")
}
