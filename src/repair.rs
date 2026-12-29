//! Applies the fixes that diagnostics are sure of until none is left. One fix can change the
//! code another one was written for, and can bring the next error to light, so the
//! project is checked again in between.

use std::collections::HashSet;

use crate::check::ITSELF;
use crate::diag::{Diagnostic, Fix};
use crate::json::escape;
use crate::patch::PatchOp;
use crate::session::{PatchReport, Session};

/// Fixes that lead from one to the next without an end are given up after this many
/// checks. An effect goes one call up with each check, so it is not a small number.
const MAX_CHECKS: usize = 1000;

/// An error that is gone, and what was done about it.
pub struct Repaired {
    pub diagnostic: Diagnostic,
    pub description: String,
}

impl Repaired {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"code\":{},\"message\":{},\"node\":{},\"fix\":{}}}",
            escape(&self.diagnostic.code),
            escape(&self.diagnostic.message),
            escape(&self.diagnostic.node),
            escape(&self.description)
        )
    }
}

/// What a program can leave to the compiler: who owns a value, what is lent, what changes,
/// which effects a function has, and that a whole number becomes one with a point. There is
/// one way to say each of these where it is missing, unlike for a name.
const PLAIN: [&str; 12] = [
    "E0201", "E0203", "E0301", "E0303", "E0402", "E0403", "E0404", "E0405", "E0406", "E0602",
    "E0604", "E0605",
];

/// Puts right only what is plain. True when no error is left.
pub fn understand(session: &mut Session) -> (bool, Vec<Repaired>) {
    // `x.as_str()` is `x`, also where the program has a type with a function `as_str`.
    let says_nothing = |d: &Diagnostic| d.fix.as_ref().is_some_and(|f| f.description == ITSELF);
    let may = |d: &Diagnostic| PLAIN.contains(&d.code.as_str()) || says_nothing(d);
    let repaired = repair_some(session, may, Session::patch_in_memory);
    (session.diagnostics().is_empty(), repaired)
}

pub fn repair(session: &mut Session) -> Vec<Repaired> {
    repair_some(session, |_| true, Session::patch)
}

type Patch = fn(&mut Session, &[PatchOp]) -> Result<PatchReport, String>;

fn repair_some(
    session: &mut Session,
    may: impl Fn(&Diagnostic) -> bool,
    patch_with: Patch,
) -> Vec<Repaired> {
    let mut repaired = Vec::new();
    // The same fix of the same code a second time would go round in circles.
    let mut tried: HashSet<String> = HashSet::new();
    for _ in 0..MAX_CHECKS {
        let before = repaired.len();
        for diagnostic in session.diagnostics().into_iter().filter(&may) {
            let Some(Fix {
                description,
                sure: true,
                patch,
            }) = diagnostic.fix.clone()
            else {
                continue;
            };
            let key: Vec<String> = patch.iter().map(PatchOp::to_json).collect();
            // One that is refused was overtaken by a fix nearby. If it is still
            // needed the next check offers it anew.
            let key = key.concat();
            if !tried.contains(&key) && patch_with(session, &patch).is_ok() {
                tried.insert(key);
                repaired.push(Repaired {
                    diagnostic,
                    description,
                });
            }
        }
        if repaired.len() == before {
            break;
        }
    }
    repaired
}
