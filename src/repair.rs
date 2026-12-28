//! Applies the fixes that diagnostics are sure of until none is left. One fix can change the
//! code another one was written for, and can bring the next error to light, so the
//! project is checked again in between.

use std::collections::HashSet;

use crate::diag::{Diagnostic, Fix};
use crate::json::escape;
use crate::patch::PatchOp;
use crate::session::Session;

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

pub fn repair(session: &mut Session) -> Vec<Repaired> {
    let mut repaired = Vec::new();
    // The same fix of the same code a second time would go round in circles.
    let mut tried: HashSet<String> = HashSet::new();
    for _ in 0..MAX_CHECKS {
        let before = repaired.len();
        for diagnostic in session.diagnostics() {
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
            if tried.insert(key.concat()) && session.patch(&patch).is_ok() {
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
