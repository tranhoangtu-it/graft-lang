//! From checked items to an executable.

use std::collections::HashMap;

use crate::ast::{Kind, Node};
use crate::check;
use crate::closure::{self, Closed, Compiled};
use crate::codegen::FnCode;
use crate::defs::{is_generic, Signatures};
use crate::instance::Instance;
use crate::link::{self, Os, Placed, Program};
use crate::lower;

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
        needed.chain(start),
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
