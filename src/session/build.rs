//! From what is cached for every item to an executable.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use super::{map_work, BuildError, BuildReport, Session};
use crate::check;
use crate::closure::{self, Closed};
use crate::codegen::FnCode;
use crate::defs::{is_generic, Signatures};
use crate::diag::Diagnostic;
use crate::instance::Instance;
use crate::link;
use crate::lower;
use crate::printer::{self, depth_of, lines_between};
use crate::project::{self, Project};

impl Session {
    pub(super) fn fill_lines(&mut self) {
        let missing: Vec<usize> = (0..self.slots.len())
            .filter(|&i| self.slots[i].lines.is_none())
            .collect();
        let items = &self.project.items;
        let depth = |i: usize| depth_of(self.inside(i));
        let missed: Vec<(usize, usize)> = missing.iter().map(|&i| (i, depth(i))).collect();
        let counts = map_work(&missed, |&(i, depth)| {
            printer::number_lines(&items[i], depth)
        });
        for (&i, n) in missing.iter().zip(counts) {
            self.slots[i].lines = Some(n);
        }
    }

    /// Every compiled function with the line it starts on in the canonical text, and
    /// after them the `instances`.
    pub(super) fn placed<'s>(
        &'s self,
        instances: &'s [(Instance, Arc<FnCode>)],
    ) -> Vec<link::Placed<'s>> {
        let mut offsets = vec![0u32; self.project.files.len()];
        let mut out = Vec::with_capacity(self.slots.len() + instances.len());
        let mut generic: HashMap<&str, (usize, u32)> = HashMap::new();
        let mut modules = vec![""; self.project.files.len()];
        for (i, (f, slot)) in self.project.items.iter().zip(&self.slots).enumerate() {
            let file = slot.file;
            offsets[file] += lines_between(modules[file], self.inside(i)) as u32;
            modules[file] = self.inside(i);
            let line = offsets[file] + f.comments.len() as u32 + 1;
            if let Some(code) = &slot.code {
                out.push(link::Placed { code, file, line });
            } else if is_generic(f) {
                generic.insert(&f.val, (file, line));
            }
            offsets[file] += slot.lines.unwrap_or(0) + 1;
        }
        out.extend(instances.iter().map(|(what, code)| {
            let place = match what {
                Instance::Fn(name, _) => generic.get(name),
                Instance::Glue(..) | Instance::Table(..) | Instance::Object(..) => None,
            };
            match place {
                Some(&(file, line)) => link::Placed { code, file, line },
                None => link::Placed::new(code),
            }
        }));
        out
    }

    /// What the compiled items need besides themselves, and the symbol the program
    /// starts with.
    fn instances(&mut self, os: link::Os) -> Result<(String, Closed), String> {
        let items = &self.project.items;
        let names = &self.names;
        let find = |name: &str| names.first(name).map(|i| &items[i]);
        let main = find("main").ok_or("internal: no `main`")?;
        let start = closure::entry(main)?;
        let needed = self
            .slots
            .iter()
            .filter_map(|s| s.code.as_ref())
            .flat_map(|c| c.needs.iter().copied());
        let found = closure::close(
            os,
            &self.sigs,
            &find,
            needed.chain(start),
            &mut self.instances,
            false,
        );
        let codes = || self.slots.iter().filter_map(|s| s.code.as_ref());
        let found = found.map_err(|e| e.among(codes()))?;
        let entry = start.map_or_else(|| "main".to_string(), Instance::symbol);
        Ok((entry, found))
    }

    /// The project, if it can be run, for who compiles it in another way than `build`.
    pub(crate) fn runnable(&mut self) -> Result<(&Project, &Signatures), Vec<Diagnostic>> {
        if !self.bad.is_empty() {
            return Err(self.diagnostics());
        }
        if let Some(d) = check::check_main(&self.project) {
            return Err(vec![d]);
        }
        self.fill_lines();
        Ok((&self.project, &self.sigs))
    }

    pub fn build(&mut self, out: &Path) -> Result<BuildReport, BuildError> {
        if !self.bad.is_empty() {
            return Err(BuildError::Diagnostics(self.diagnostics()));
        }
        if let Some(d) = check::check_main(&self.project) {
            return Err(BuildError::Diagnostics(vec![d]));
        }
        // The lines runtime errors report are those of the canonical text.
        self.fill_lines();
        let missing: Vec<usize> = (0..self.slots.len())
            .filter(|&i| {
                let item = &self.project.items[i];
                self.slots[i].code.is_none() && lower::has_code(item)
            })
            .collect();
        let items = &self.project.items;
        let sigs = &self.sigs;
        let generated = map_work(&missing, |&i| lower::compile_item(&items[i], sigs));
        for (&i, code) in missing.iter().zip(generated) {
            let code = code.map_err(|e| BuildError::Failed(format!("codegen failed: {e}")))?;
            self.slots[i].code = code;
        }
        let os = link::Os::host();
        let (entry, instances) = self
            .instances(os)
            .map_err(|e| BuildError::Failed(format!("codegen failed: {e}")))?;
        let mut image = std::mem::take(&mut self.image);
        let program = link::Program {
            files: project::file_names(&self.project.files),
            functions: self.placed(&instances),
            entry,
        };
        link::link_into(os, &program, &mut image)
            .map_err(|e| BuildError::Failed(format!("link failed: {e}")))?;
        self.image = image;
        link::write_executable(out, &self.image, os)
            .map_err(|e| BuildError::Failed(format!("cannot write `{}`: {e}", out.display())))?;
        Ok(BuildReport {
            bytes: self.image.len(),
            regenerated: missing.len(),
        })
    }
}
