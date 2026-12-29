//! What `?`, `.into()` and `Name::from(x)` do follows from functions they do not name. A
//! session that gets another one of those says and builds what a new check of the text does.

mod common;

use std::path::Path;

use graft::build;
use graft::check::{check_project, signatures};
use graft::diag::Diagnostic;
use graft::link::Os;
use graft::parser::parse_file;
use graft::patch::PatchOp;
use graft::project::{Project, SourceFile};
use graft::serve::Session;

fn json_of(d: &[Diagnostic]) -> Vec<String> {
    d.iter().map(Diagnostic::to_json).collect()
}

/// Checks the text of the session from scratch, and builds it both ways when it is right.
fn agrees(s: &mut Session, out: &Path, after: &str) {
    let (path, text) = s.canonical_files().swap_remove(0);
    let parsed = parse_file(&text, 0).expect("canonical text parses");
    let project = Project {
        files: vec![SourceFile::new(path, text.clone())],
        items: parsed.items,
    };
    let fresh = json_of(&check_project(&project));
    assert_eq!(json_of(&s.diagnostics()), fresh, "after {after}\n{text}");
    if !fresh.is_empty() {
        return;
    }
    let sigs = signatures(&project.items);
    let want = build::compile(Os::host(), &project.items, &sigs, "main")
        .and_then(|c| c.link(vec!["main.gft".to_string()]))
        .expect("it builds");
    s.build(out).ok().expect("the session builds it as well");
    let got = std::fs::read(out).expect("an executable");
    assert!(want == got, "another executable after {after}\n{text}");
}

fn op(kind: &str, at: &str, with: Option<&str>) -> PatchOp {
    PatchOp {
        op: kind.into(),
        at: at.into(),
        expect_hash: None,
        expect_item: None,
        index: None,
        with: with.map(String::from),
    }
}

#[test]
fn a_session_knows_what_conversions_depend_on() {
    let text = r#"
enum Problem { Number(ParseIntError), Text(string), Code(i64) }

struct Even(i64);

fn Problem::from_ParseIntError(e: ParseIntError) -> Problem { Problem::Number(e) }

fn number(text: &string) -> result<i64, Problem> {
    let n: i64 = text.parse()?;
    ok(n)
}

fn made(text: string) -> Problem { text.into() }

fn coded(n: i64) -> Problem { Problem::from(n) }

fn even(n: i64) -> result<Even, string> { n.try_into() }

fn read(text: &string) -> result<Even, string> { text.parse() }

fn main() {
    print("{:?} {:?} {:?}", number("x"), made("y"), coded(3));
    if let ok(e) = even(4) { print(e.0); }
    if let ok(e) = read("5") { print(e.0); }
}
"#;
    let scratch = common::scratch_dir("session-conversions");
    std::fs::create_dir_all(&scratch).expect("a folder to work in");
    let out = scratch.join("out.exe");
    let Ok(mut s) = Session::from_sources(&[("main.gft", text)]) else {
        panic!("it does not parse");
    };
    agrees(&mut s, &out, "opening it");
    let add = |text: &str| op("insert", "", Some(text));
    let steps = [
        add("fn Problem::from_string(s: string) -> Problem { Problem::Text(s) }"),
        add("fn Problem::from_i64(n: i64) -> Problem { Problem::Code(n) }"),
        add("fn Even::try_from(n: i64) -> result<Even, string> { if n % 2 == 0 { ok(Even(n)) } else { err(\"odd\") } }"),
        add("fn Even::from_str(s: &string) -> result<Even, string> { ok(Even(len(s))) }"),
        op("replace", "Problem::from_i64", Some("fn Problem::from_i64(n: &i64) -> Problem { Problem::Text(\"{n}\") }")),
        op("replace", "Problem::from_ParseIntError", Some("fn Problem::from_ParseIntError(e: &ParseIntError) -> Problem { Problem::Text(\"{e}\") }")),
        op("delete", "Problem::from_string", None),
        op("replace", "Even::from_str", Some("fn Even::from_str(s: &string) -> result<Even, i64> { ok(Even(len(s))) }")),
        add("fn Problem::from_text(s: &string) -> Problem { Problem::Code(len(s)) }"),
        op("delete", "Even::from_str", None),
        op("delete", "Problem::from_ParseIntError", None),
        op("replace", "Even::try_from", Some("fn Even::try_from(n: string) -> result<Even, string> { ok(Even(len(n))) }")),
    ];
    for mut step in steps {
        if step.op != "insert" {
            let tree = s.tree(&step.at).expect("the item is there");
            step.expect_hash = Some(tree[0].hash.clone());
        }
        let what = step.to_json();
        s.patch(&[step]).unwrap_or_else(|e| panic!("{what}: {e}"));
        agrees(&mut s, &out, &what);
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
