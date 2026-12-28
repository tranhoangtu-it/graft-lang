//! `graft test`: runs every function called `test_..` of a project.
//!
//! One program holds them all and runs the one named by its argument, so each test
//! starts afresh and one that fails, loops or runs out of memory takes no other
//! with it.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use crate::ast::{type_params, Kind, Node};
use crate::build;
use crate::check;
use crate::defs::{last_part, written_type};
use crate::diag::Diagnostic;
use crate::json::escape;
use crate::link::{self, Os};
use crate::par::par_map;
use crate::parser::parse_file;
use crate::project::{file_names, Project, SourceFile};
use crate::runner::{self, Input};
use crate::types::Ty;

const PREFIX: &str = "test_";
/// How long one test may take.
const LIMIT: Duration = Duration::from_secs(60);
/// Most output of one test that is kept.
const OUTPUT_CAP: usize = 64 * 1024;
/// The function that picks the test. No function of a project can have this name.
const DRIVER: &str = "run one test";

/// How one test went.
pub struct Outcome {
    pub name: String,
    /// Why it failed.
    pub error: Option<String>,
    /// What it printed.
    pub stdout: String,
    pub micros: u128,
}

pub enum TestError {
    Diagnostics(Vec<Diagnostic>),
    Failed(String),
}

/// Whether an item is a test: a function called `test_..` without parameters.
fn is_test(item: &Node) -> bool {
    item.kind == Kind::Fn && last_part(&item.val).starts_with(PREFIX)
}

/// Whether the test can fail with an `err`; an error for one that cannot be run.
fn returns_result(f: &Node) -> Result<bool, String> {
    let plain = f.kids[0].kids.is_empty() && type_params(f).is_empty();
    match written_type(&f.kids[1]) {
        Ty::Unit if plain => Ok(false),
        Ty::Named("result", [Ty::Unit, _]) if plain => Ok(true),
        _ => Err(format!(
            "the test `{}` must take no parameters and return nothing, or a `result<unit, E>`",
            f.val
        )),
    }
}

/// The source of the function that runs the test named by the first argument.
fn driver(tests: &[&Node]) -> Result<String, String> {
    let effects = check::KNOWN_EFFECTS.join(", ");
    let mut text = format!("fn driver() uses {effects} {{\n    let given = args();\n");
    for t in tests {
        let call = if returns_result(t)? {
            format!(
                "match {}() {{\n            ok(_) => {{}}\n            err(e) => {{\n                eprint(\"error: {{}}\", e);\n                exit(1);\n            }}\n        }}",
                t.val
            )
        } else {
            format!("{}();", t.val)
        };
        text.push_str(&format!(
            "    if given[0] == \"{}\" {{\n        {call}\n    }}\n",
            t.val
        ));
    }
    text.push_str("}\n");
    Ok(text)
}

/// Runs the tests of a project without errors whose name contains `filter`, several
/// at a time. The outcomes are in the order of the source.
pub fn run(mut project: Project, filter: &str) -> Result<Vec<Outcome>, TestError> {
    let failed = TestError::Failed;
    let tests: Vec<&Node> = project
        .items
        .iter()
        .filter(|i| is_test(i) && i.val.contains(filter))
        .collect();
    if tests.is_empty() {
        return Ok(Vec::new());
    }
    let names: Vec<String> = tests.iter().map(|t| t.val.clone()).collect();
    let text = driver(&tests).map_err(failed)?;
    let parsed = parse_file(&text, project.files.len() as u32)
        .map_err(|e| TestError::Failed(format!("internal error: {}", e.msg)))?;
    project.files.push(SourceFile::new("<tests>", text));
    project.items.extend(parsed.items.into_iter().map(|mut f| {
        f.val = DRIVER.to_string();
        f
    }));
    let sigs = check::signatures(&project.items);
    if let Some(d) = project.items.last() {
        let diags = check::check_function(&project, &sigs, d);
        if !diags.is_empty() {
            return Err(TestError::Diagnostics(diags));
        }
    }
    let os = Os::host();
    let image = build::compile(os, &project.items, &sigs, DRIVER)
        .and_then(|c| c.link(file_names(&project.files)))
        .map_err(failed)?;
    let exe = scratch_file("test");
    link::write_executable(&exe, &image, os)
        .map_err(|e| TestError::Failed(format!("cannot write `{}`: {e}", exe.display())))?;
    let outcomes = par_map(&names, |name| run_one(&exe, name));
    // Best effort: it is in the folder for temporary files.
    let _ = fs::remove_file(&exe);
    outcomes
        .into_iter()
        .collect::<Result<_, _>>()
        .map_err(failed)
}

/// A name for an executable that is run once and removed.
pub fn scratch_file(what: &str) -> PathBuf {
    let mut name = format!("graft-{what}-{}", std::process::id());
    let ext = Os::host().exe_extension();
    if !ext.is_empty() {
        name = format!("{name}.{ext}");
    }
    std::env::temp_dir().join(name)
}

fn run_one(exe: &std::path::Path, name: &str) -> Result<Outcome, String> {
    let input = Input {
        args: vec![name.to_string()],
        ..Input::default()
    };
    let r = runner::run(exe, &input, LIMIT, OUTPUT_CAP)
        .map_err(|e| format!("cannot run `{}`: {e}", exe.display()))?;
    let error = match r.exit {
        Some(0) => None,
        Some(code) if r.stderr.is_empty() => Some(format!("it ended with exit code {code}")),
        Some(_) => Some(r.stderr.trim_end().to_string()),
        None if r.timed_out => Some(format!("it was stopped after {} s", LIMIT.as_secs())),
        None => Some("it was ended by the system".to_string()),
    };
    Ok(Outcome {
        name: name.to_string(),
        error,
        stdout: r.stdout,
        micros: r.micros,
    })
}

/// The report for machines: the counts, and every test that failed.
pub fn report_json(outcomes: &[Outcome]) -> String {
    let failures: Vec<String> = outcomes
        .iter()
        .filter_map(|o| {
            let error = o.error.as_deref()?;
            Some(format!(
                "{{\"name\":{},\"error\":{},\"stdout\":{}}}",
                escape(&o.name),
                escape(error),
                escape(&o.stdout)
            ))
        })
        .collect();
    format!(
        "\"ok\":{},\"passed\":{},\"failed\":{},\"failures\":[{}]",
        failures.is_empty(),
        outcomes.len() - failures.len(),
        failures.len(),
        failures.join(",")
    )
}

/// The report for people: one line for each test.
pub fn report_human(outcomes: &[Outcome]) -> String {
    let mut out = String::new();
    let indented = |text: &str| -> String { text.lines().map(|l| format!("    {l}\n")).collect() };
    let mut failed = 0;
    for o in outcomes {
        match &o.error {
            None => out.push_str(&format!("ok     {} ({} ms)\n", o.name, o.micros / 1000)),
            Some(error) => {
                failed += 1;
                out.push_str(&format!("FAILED {}\n{}", o.name, indented(error)));
                if !o.stdout.is_empty() {
                    out.push_str(&format!("  it printed\n{}", indented(&o.stdout)));
                }
            }
        }
    }
    if outcomes.is_empty() {
        out.push_str("no function called `test_..` found\n");
    }
    out.push_str(&format!(
        "{} passed, {failed} failed",
        outcomes.len() - failed
    ));
    out
}
