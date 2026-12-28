//! The heap runtime: Graft source compiled once per process and linked into the
//! programs that use it. See `prelude.gft` for the allocator and the vec routines.

use std::sync::OnceLock;

use crate::check;
use crate::codegen::FnCode;
use crate::lower::compile_item;
use crate::parser::parse_file;
use crate::project::{Project, SourceFile};

/// The path the prelude's diagnostics carry. A project whose first file has this
/// path may use the `__` builtins and define `__` functions; no user file can.
pub const PATH: &str = "<prelude>";

const SOURCE: &str = include_str!("prelude.gft");

/// The prelude as a project, to check or inspect.
pub fn project() -> Result<Project, String> {
    let parsed = parse_file(SOURCE, 0).map_err(|e| format!("the prelude does not parse: {e:?}"))?;
    Ok(Project {
        files: vec![SourceFile {
            path: PATH.to_string(),
            text: SOURCE.to_string(),
        }],
        items: parsed.items,
    })
}

/// The compiled prelude functions, built on first use.
pub(crate) fn functions() -> Result<&'static [FnCode], String> {
    static CODE: OnceLock<Result<Vec<FnCode>, String>> = OnceLock::new();
    CODE.get_or_init(build)
        .as_ref()
        .map(Vec::as_slice)
        .map_err(Clone::clone)
}

fn build() -> Result<Vec<FnCode>, String> {
    let project = project()?;
    if let Some(d) = check::check_project(&project).first() {
        return Err(format!("the prelude does not check: {}", d.to_human()));
    }
    let sigs = check::runtime_signatures(&project.items);
    let mut out = Vec::new();
    for item in &project.items {
        if let Some(code) = compile_item(item, &sigs)? {
            out.push(code);
        }
    }
    Ok(out)
}
