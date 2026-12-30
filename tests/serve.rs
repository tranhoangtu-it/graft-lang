//! The server keeps check results between edits. Whatever it caches must never
//! disagree with checking the saved files from scratch.

mod common;

use std::io::Cursor;
use std::path::PathBuf;

use common::random_program::{program, Rng};
use graft::build;
use graft::check::{check_main, check_project, signatures};
use graft::defs::Signatures;
use graft::diag::Diagnostic;
use graft::json::{self, Json};
use graft::link::Os;
use graft::parser::parse_in;
use graft::patch::PatchOp;
use graft::printer;
use graft::project::{file_names, module_of_path, Project, SourceFile};
use graft::repair::repair;
use graft::serve::{serve, Session, TreeNode};

fn reload(files: &[(String, String)]) -> Project {
    let mut sources = Vec::new();
    let mut items = Vec::new();
    for (k, (path, text)) in files.iter().enumerate() {
        let module = module_of_path(path).expect("a module");
        let parsed = parse_in(text, k as u32, &module).expect("canonical text must parse");
        assert_eq!(
            &printer::print_items(parsed.items.iter(), &parsed.end_comments, &module),
            text,
            "canonical text must print back to itself"
        );
        sources.push(SourceFile::new(path.clone(), text.clone()));
        items.extend(parsed.items);
    }
    Project {
        files: sources,
        items,
    }
}

fn built_from_scratch(project: &Project, sigs: &Signatures) -> Vec<u8> {
    let built = build::compile(Os::host(), &project.items, sigs, "main");
    let built = built.unwrap_or_else(|why| {
        let texts: Vec<&str> = project.files.iter().map(|f| f.text.as_str()).collect();
        panic!("{why}\n{}", texts.join("\n"))
    });
    built.link(file_names(&project.files)).expect("links")
}

fn json_of(diags: &[Diagnostic]) -> Vec<String> {
    diags.iter().map(Diagnostic::to_json).collect()
}

fn from_scratch(files: &[(String, String)]) -> Vec<String> {
    json_of(&check_project(&reload(files)))
}

const EXPRS: &[&str] = &[
    "0",
    "1 + 2",
    "7 % 3",
    "(-5)",
    "100",
    "true",
    "zz",
    "nope(3)",
    "b::helper(4)",
    "helper(5)",
    "(1 < 2)",
    "1 + true",
    "!1",
    "g1(1)",
    "g2(1)",
    "g3(1, 2)",
    "\"some text\"",
    "1.5",
    "none",
    "some(1)",
    "[1, 2]",
    "len(p0)",
    "E0::V0",
    "p1.a0",
    "p2[0]",
    "mk3(4)",
    "format(\"{}\", 1)",
    "if true { 1 } else { 2 }",
];
const STMTS: &[&str] = &[
    "let zz: i64 = 1;",
    "print(1);",
    "return;",
    "return 1;",
    "zz = 2;",
    "let aa: bool = 1;",
    "let mut mm: i64 = 3;",
    "if true { return; }",
    "while 1 { }",
    "for i in 0..3 { print(i); }",
    "for x in p0 { print(\"{}\", x); }",
    "match p0 { some(x) => print(\"{}\", x), none => {} }",
    "p0 = p0;",
    "break;",
    "let ss: string = mk3(2) + \"!\";",
];
const VARIANTS: &[&str] = &["V9", "V9(i64)", "V0", "V9(string, nope)"];
const ARMS: &[&str] = &[
    "_ => {}",
    "none => 1",
    "E0::V0 => { return; }",
    "3 => print(3)",
];
const TYPES: &[&str] = &[
    "i64",
    "bool",
    "unit",
    "string",
    "f64",
    "vec<i64>",
    "option<string>",
    "S0",
    "E0",
    "nope",
];
const EFFECTS: &[&str] = &["uses io", "uses net"];
const PARAMS: &[&str] = &["q: bool", "q: i64", "q: unit"];

fn is_expr(kind: &str) -> bool {
    matches!(
        kind,
        "int"
            | "float"
            | "bool"
            | "str"
            | "var"
            | "unary"
            | "binary"
            | "call"
            | "index"
            | "field"
            | "array"
            | "struct_lit"
            | "ref"
    )
}

fn is_stmt(kind: &str) -> bool {
    matches!(
        kind,
        "let"
            | "let_mut"
            | "assign"
            | "assign_index"
            | "if"
            | "match"
            | "while"
            | "for_range"
            | "for_each"
            | "break"
            | "return"
            | "expr_stmt"
    )
}

fn pick<'a, T>(rng: &mut Rng, xs: &'a [T]) -> &'a T {
    &xs[rng.below(xs.len())]
}

fn pick_node<'a>(
    rng: &mut Rng,
    nodes: &'a [TreeNode],
    want: &dyn Fn(&str) -> bool,
) -> Option<&'a TreeNode> {
    let hits: Vec<&TreeNode> = nodes.iter().filter(|n| want(n.kind)).collect();
    (!hits.is_empty()).then(|| hits[rng.below(hits.len())])
}

fn op(
    kind: &str,
    at: &str,
    hash: Option<&str>,
    index: Option<usize>,
    with: Option<&str>,
) -> PatchOp {
    PatchOp {
        op: kind.to_string(),
        at: at.to_string(),
        expect_hash: hash.map(str::to_string),
        expect_item: None,
        index,
        with: with.map(str::to_string),
    }
}

fn function_text(rng: &mut Rng, name: &str) -> String {
    match rng.below(6) {
        0 => format!("fn {name}(a: i64) -> i64 {{\n    return a + 1;\n}}\n"),
        1 => format!("fn {name}() uses io {{\n    print(1);\n}}\n"),
        2 => format!("fn {name}(a: bool) -> bool {{\n    return !a;\n}}\n"),
        3 => format!(
            "fn {name}(a: i64, b: i64) -> i64 {{\n    let zz: i64 = a * b;\n    return zz;\n}}\n"
        ),
        4 => format!("fn {name}() -> i64 {{\n    print(1);\n}}\n"),
        _ => format!("fn {name}(a: i64) {{\n    // note\n    let x: i64 = a;\n}}\n"),
    }
}

/// Functions that may be edited now, as (how a patch names it, its name): by
/// name, or by position, which also reaches the second of two equal names.
fn candidates(rng: &mut Rng, s: &Session, avoid: &[String]) -> Vec<(String, String)> {
    s.names()
        .enumerate()
        .map(|(i, n)| {
            let by = if rng.pct(30) {
                format!("#{i}")
            } else {
                n.to_string()
            };
            (by, n.to_string())
        })
        .filter(|(by, _)| !avoid.contains(by))
        .collect()
}

/// `tree` writes paths from the function's name; make them start with `by`.
fn retarget(mut op: PatchOp, name: &str, by: &str) -> PatchOp {
    if let Some(rest) = op.at.strip_prefix(name) {
        if rest.is_empty() || rest.starts_with('/') {
            op.at = format!("{by}{rest}");
        }
    }
    op
}

/// One random edit built from the current trees, so its hashes are fresh.
fn random_edit(
    rng: &mut Rng,
    s: &Session,
    avoid: &mut Vec<String>,
    fresh: &mut usize,
) -> Option<PatchOp> {
    let cands = candidates(rng, s, avoid);
    let add_function = rng.below(10) < 2 || cands.is_empty();
    if add_function {
        let name = match rng.below(4) {
            0 => "print".to_string(),
            1 if !cands.is_empty() => pick(rng, &cands).1.clone(),
            _ => {
                *fresh += 1;
                format!("g{fresh}")
            }
        };
        let text = function_text(rng, &name);
        let index = rng.pct(40).then(|| rng.below(s.functions() + 1));
        return Some(op("insert", "", None, index, Some(&text)));
    }
    let (by, f) = pick(rng, &cands).clone();
    avoid.push(by.clone());
    let nodes = s.tree(&by)?;
    let stale = rng.pct(4);
    let hash = |n: &TreeNode| {
        Some(if stale {
            "0000000000000000".to_string()
        } else {
            n.hash.clone()
        })
    };
    let h = |n: &TreeNode| hash(n);
    let edit = match rng.below(17) {
        13 => {
            // Into a list of fields, variants or arms.
            let n = pick_node(rng, &nodes, &|k| matches!(k, "struct" | "enum" | "match"))?;
            let with = match n.kind {
                "struct" => pick(rng, PARAMS),
                "enum" => pick(rng, VARIANTS),
                _ => pick(rng, ARMS),
            };
            let index = rng.pct(60).then(|| rng.below(3));
            Some(op("insert", &n.path, h(n).as_deref(), index, Some(with)))
        }
        14 => {
            let n = pick_node(rng, &nodes, &|k| matches!(k, "arm" | "variant" | "param"))?;
            Some(op("delete", &n.path, h(n).as_deref(), None, None))
        }
        0..=3 => {
            let n = pick_node(rng, &nodes, &is_expr)?;
            Some(op(
                "replace",
                &n.path,
                h(n).as_deref(),
                None,
                Some(pick(rng, EXPRS)),
            ))
        }
        4 | 5 => {
            let n = pick_node(rng, &nodes, &is_stmt)?;
            Some(op(
                "replace",
                &n.path,
                h(n).as_deref(),
                None,
                Some(pick(rng, STMTS)),
            ))
        }
        6 => {
            let n = pick_node(rng, &nodes, &is_stmt)?;
            Some(op("delete", &n.path, h(n).as_deref(), None, None))
        }
        7 | 8 => {
            let n = pick_node(rng, &nodes, &|k| k == "block")?;
            let index = rng.pct(60).then(|| rng.below(3));
            Some(op(
                "insert",
                &n.path,
                h(n).as_deref(),
                index,
                Some(pick(rng, STMTS)),
            ))
        }
        9 => {
            let n = pick_node(rng, &nodes, &|k| k == "type")?;
            Some(op(
                "replace",
                &n.path,
                h(n).as_deref(),
                None,
                Some(pick(rng, TYPES)),
            ))
        }
        10 => {
            let n = pick_node(rng, &nodes, &|k| k == "effects")?;
            Some(op(
                "replace",
                &n.path,
                h(n).as_deref(),
                None,
                Some(pick(rng, EFFECTS)),
            ))
        }
        11 => {
            let n = pick_node(rng, &nodes, &|k| k == "param")?;
            Some(op(
                "replace",
                &n.path,
                h(n).as_deref(),
                None,
                Some(pick(rng, PARAMS)),
            ))
        }
        12 => Some(op("delete", &f, h(&nodes[0]).as_deref(), None, None)),
        _ => {
            let name = if rng.pct(25) {
                *fresh += 1;
                format!("g{fresh}")
            } else {
                f.clone()
            };
            let text = function_text(rng, &name);
            Some(op(
                "replace",
                &f,
                h(&nodes[0]).as_deref(),
                None,
                Some(&text),
            ))
        }
    };
    edit.map(|o| retarget(o, &f, &by))
}

/// What `b.gft` holds besides two small functions: items that others depend on, each in several
/// forms that all fit together. A change of one of them has to reach the code of the others.
const FORMS: &[(&str, &[&str])] = &[
    ("b::STEP", &["const STEP: i64 = 1;\n", "const STEP: i64 = -7;\n"]),
    (
        "b::Pair",
        &[
            "struct Pair {\n    left: i64,\n    right: i64,\n}\n",
            "struct Pair {\n    right: i64,\n    left: i64,\n}\n",
        ],
    ),
    (
        "b::Wide",
        &[
            "struct Wide {\n    name: string,\n    left: i64,\n}\n",
            "struct Wide {\n    left: i64,\n    name: string,\n}\n",
        ],
    ),
    (
        "b::pair",
        &[
            "fn pair(n: i64) -> Pair {\n    return Pair { left: n, right: STEP };\n}\n",
            "fn pair(n: i64) -> Wide {\n    return Wide { left: n, name: to_string(n) };\n}\n",
        ],
    ),
    (
        "b::twice",
        &[
            "fn twice<T>(x: T) -> vec<T> {\n    return [clone(x), x];\n}\n",
            "fn twice<T>(x: T) -> vec<T> {\n    return [clone(x), clone(x), x];\n}\n",
            "fn twice<T>(x: &T) -> vec<T> {\n    return [clone(x), clone(x)];\n}\n",
        ],
    ),
    (
        "b::scaled",
        &[
            "fn scaled(x: i64) -> i64 {\n    return x * 2;\n}\n",
            "fn scaled(x: f64) -> i64 {\n    return to_i64(x * 2.0);\n}\n",
            "fn scaled(x: &i64) -> i64 {\n    return x + 5;\n}\n",
        ],
    ),
    (
        "b::less",
        &[
            "fn less(a: &i64, b: &i64) -> bool {\n    return a < b;\n}\n",
            "fn less(a: &i64, b: &i64) -> bool {\n    return a > b;\n}\n",
        ],
    ),
    (
        "b::around",
        &[
            "fn around<T>(x: T) -> i64 {\n    return scaled(3) + len(twice(x));\n}\n",
            "fn around<T>(x: T) -> i64 {\n    return len(twice(x)) + scaled(4);\n}\n",
        ],
    ),
    (
        "b::all",
        &[
            "fn all(n: i64) -> i64 {\n    let p = pair(n);\n    let mut list = twice(p.left + STEP);\n    sort_by(&mut list, less);\n    return list[0] + scaled(3) + around(\"a\") + figures(n) + both(Disc { r: n, label: \"d\" });\n}\n",
        ],
    ),
    (
        "b::Figure",
        &[
            "trait Figure {\n    fn size(self: &Self) -> i64;\n    fn name(self: &Self) -> string;\n}\n",
            "trait Figure {\n    fn name(self: &Self) -> string;\n    fn size(self: &Self) -> i64;\n}\n",
            "trait Figure {\n    fn name(self: &Self) -> string;\n    fn grow(self: &mut Self, by: i64);\n    fn size(self: &Self) -> i64;\n}\n",
            "trait Figure: Debug {\n    fn size(self: &Self) -> i64;\n    fn name(self: &Self) -> string;\n}\n",
        ],
    ),
    (
        "b::Disc",
        &[
            "struct Disc {\n    r: i64,\n    label: string,\n}\n",
            "struct Disc {\n    label: string,\n    r: i64,\n}\n",
        ],
    ),
    (
        "b::Disc::size",
        &[
            "fn Disc::size(self: &Disc) -> i64 {\n    return self.r * STEP;\n}\n",
            "fn Disc::size(self: &Disc) -> i64 {\n    return self.r + 1;\n}\n",
        ],
    ),
    (
        "b::Disc::name",
        &[
            "fn Disc::name(self: &Disc) -> string {\n    return clone(self.label);\n}\n",
            "fn Disc::name(self: &Disc) -> string {\n    return \"disc\";\n}\n",
        ],
    ),
    (
        "b::Disc::grow",
        &["fn Disc::grow(self: &mut Disc, by: i64) {\n    self.r += by;\n}\n"],
    ),
    ("b::Dot", &["struct Dot;\n", "enum Dot { Dot, Other }\n"]),
    (
        "b::Dot::size",
        &["fn Dot::size(self: &Dot) -> i64 {\n    return 1;\n}\n"],
    ),
    (
        "b::Dot::name",
        &["fn Dot::name(self: &Dot) -> string {\n    return \"dot\";\n}\n"],
    ),
    (
        "b::Dot::grow",
        &["fn Dot::grow(self: &mut Dot, by: i64) {\n    let _ = by;\n}\n"],
    ),
    (
        "b::figures",
        &[
            "fn figures(n: i64) -> i64 {\n    let list: vec<dyn Figure> = [Disc { r: n, label: \"a\" }, Disc { r: 2, label: \"bc\" }];\n    let mut sum = 0;\n    for f in list {\n        sum += f.size() + len(f.name());\n    }\n    return sum;\n}\n",
            "fn figures(n: i64) -> i64 {\n    let one = Disc { r: n, label: \"abc\" };\n    let lent: &dyn Figure = &one;\n    return lent.size() + len(lent.name());\n}\n",
        ],
    ),
    (
        "b::both",
        &[
            "fn both<T: Figure>(t: T) -> i64 {\n    let boxed: dyn Figure = t;\n    return boxed.size() + part(&boxed);\n}\n",
            "fn both<T: Figure>(t: T) -> i64 {\n    return part(&t) + len(t.name());\n}\n",
        ],
    ),
    (
        "b::part",
        &["fn part<T: Figure>(t: &T) -> i64 {\n    return t.size();\n}\n"],
    ),
];

/// Edits that keep a well-typed program well-typed, so the project stays
/// clean long enough to build between them.
fn valid_edit(
    rng: &mut Rng,
    s: &Session,
    avoid: &mut Vec<String>,
    fresh: &mut usize,
) -> Option<PatchOp> {
    if rng.pct(30) {
        let (name, forms) = pick(rng, FORMS);
        let by = name.to_string();
        if !avoid.contains(&by) {
            avoid.push(by);
            let hash = &s.tree(name)?[0].hash;
            return Some(op(
                "replace",
                name,
                Some(hash),
                None,
                Some(pick(rng, forms)),
            ));
        }
    }
    let mut cands = candidates(rng, s, avoid);
    cands.retain(|c| !FORMS.iter().any(|(name, _)| *name == c.1));
    let own: Vec<&(String, String)> = cands.iter().filter(|c| c.1.starts_with('g')).collect();
    if rng.below(10) < 3 || cands.is_empty() {
        *fresh += 1;
        let name = format!("g{fresh}");
        let text = function_text(rng, &name);
        let text = if text.contains("print(1)") || text.contains("-> i64 {\n    print") {
            format!("fn {name}(a: i64) -> i64 {{\n    return a + 1;\n}}\n")
        } else {
            text
        };
        let index = rng.pct(40).then(|| rng.below(s.functions() + 1));
        return Some(op("insert", "", None, index, Some(&text)));
    }
    if rng.pct(15) && !own.is_empty() {
        let (by, _) = (*pick(rng, &own)).clone();
        avoid.push(by.clone());
        let nodes = s.tree(&by)?;
        return Some(op("delete", &by, Some(&nodes[0].hash), None, None));
    }
    let (by, f) = pick(rng, &cands).clone();
    avoid.push(by.clone());
    let nodes = s.tree(&by)?;
    let edit = match rng.below(10) {
        0..=4 => {
            let n = pick_node(rng, &nodes, &|k| k == "int")?;
            Some(op(
                "replace",
                &n.path,
                Some(&n.hash),
                None,
                Some(pick(rng, &["0", "7", "(-5)", "100", "b::helper(2)"])),
            ))
        }
        5 | 6 => {
            let n = pick_node(rng, &nodes, &|k| k == "bool")?;
            Some(op(
                "replace",
                &n.path,
                Some(&n.hash),
                None,
                Some(pick(rng, &["true", "false", "b::flag(4)"])),
            ))
        }
        _ => {
            let n = pick_node(rng, &nodes, &|k| k == "block")?;
            Some(op(
                "insert",
                &n.path,
                Some(&n.hash),
                Some(0),
                Some("let zq: i64 = 1;"),
            ))
        }
    };
    edit.map(|o| retarget(o, &f, &by))
}

/// What a careful agent puts in never leads to an error, or the test above would build little.
#[test]
fn every_form_fits_with_the_first_ones_of_the_others() {
    for (name, forms) in FORMS {
        for form in *forms {
            let mut s = start(1);
            assert_eq!(json_of(&s.diagnostics()), Vec::<String>::new());
            let hash = s.tree(name).expect("it is there")[0].hash.clone();
            s.patch(&[op("replace", name, Some(&hash), None, Some(form))])
                .expect("it applies");
            assert_eq!(json_of(&s.diagnostics()), Vec::<String>::new(), "{form}");
        }
    }
}

/// The outline says where each function sits in the canonical text of its
/// file and how many errors it has: the lines it names must be the function's
/// own text, and the error counts must add up to the diagnostics.
fn assert_outline_matches(s: &mut Session, files: &[(String, String)], errors: usize, label: &str) {
    let paths: Vec<String> = s.file_paths().into_iter().map(str::to_string).collect();
    let outline = s.outline();
    for (i, f) in outline.iter().enumerate() {
        let (_, file_text) = files
            .iter()
            .find(|(path, _)| *path == paths[f.file])
            .expect("the file of an outlined function");
        let lines: Vec<&str> = file_text.lines().collect();
        let mut own = lines[f.line - 1..f.line - 1 + f.lines].join("\n");
        own.push('\n');
        assert_eq!(
            Some(own),
            s.text(&format!("#{i}")),
            "outline of `{}` at line {}; {label}",
            f.name,
            f.line
        );
    }
    let counted: usize = outline.iter().map(|f| f.errors).sum();
    assert_eq!(counted, errors, "outline error counts; {label}");
}

fn start(seed: u64) -> Session {
    let a = program(seed).replacen(
        "fn main() uses io {\n",
        "fn main() uses io {\n    print(b::all(3));\n",
        1,
    );
    let forms: Vec<&str> = FORMS.iter().map(|(_, forms)| forms[0]).collect();
    let small = "fn helper(x: i64) -> i64 {\n    return x + 1;\n}\n\nfn flag(x: i64) -> bool {\n    return x > 3;\n}\n\n// the end\n";
    let b = forms.join("\n") + "\n" + small;
    Session::from_sources(&[("main.gft", &a), ("b.gft", &b)]).expect("generated program parses")
}

fn temp_dir(tag: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "graft-serve-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// The lists are long, so only what differs is worth showing.
fn assert_same(kept: &[String], fresh: &[String], label: &str) {
    let only_in = |a: &[String], b: &[String]| -> Vec<String> {
        a.iter().filter(|d| !b.contains(d)).cloned().collect()
    };
    assert!(
        kept == fresh,
        "{label}\nonly kept: {:#?}\nonly from scratch: {:#?}",
        only_in(kept, fresh),
        only_in(fresh, kept)
    );
}

/// How often things happened while editing at random.
#[derive(Default)]
struct Tally {
    applied: u64,
    refused: u64,
    with_errors: u64,
    built: u64,
}

/// Edits one program at random and compares with starting over after every step.
fn edit_at_random(seed: u64, out: &std::path::Path) -> Tally {
    let mut tally = Tally::default();
    let mut s = start(seed);
    let mut rng = Rng::new(seed ^ 0xA5A5);
    let mut fresh = 0;
    // An agent that makes no mistakes, whose project is built now and then.
    let is_careful = seed.is_multiple_of(2);
    let mut clean = s.canonical_files();
    assert_eq!(
        json_of(&s.diagnostics()),
        from_scratch(&clean),
        "seed {seed} at open"
    );
    for step in 0..30 {
        let before_files = s.canonical_files();
        let before_diags = json_of(&s.diagnostics());
        let mut avoid = Vec::new();
        let count = 1 + rng.below(3);
        let fixes: Vec<Vec<PatchOp>> = s
            .diagnostics()
            .iter()
            .filter_map(|d| d.fix.as_ref().map(|f| f.patch.clone()))
            .collect();
        // Like an agent: often apply the repair a diagnostic offers.
        let ops: Vec<PatchOp> = if is_careful {
            (0..count)
                .filter_map(|_| valid_edit(&mut rng, &s, &mut avoid, &mut fresh))
                .collect()
        } else if !fixes.is_empty() && rng.pct(35) {
            pick(&mut rng, &fixes).clone()
        } else {
            (0..count)
                .filter_map(|_| random_edit(&mut rng, &s, &mut avoid, &mut fresh))
                .collect()
        };
        if ops.is_empty() {
            continue;
        }
        if !is_careful && rng.pct(5) {
            repair(&mut s);
            let label = format!("seed {seed} step {step}: every fix");
            assert_same(
                &json_of(&s.diagnostics()),
                &from_scratch(&s.canonical_files()),
                &label,
            );
            continue;
        }
        let label = format!("seed {seed} step {step}: {ops:?}");
        match s.patch(&ops) {
            Ok(_) => tally.applied += 1,
            Err(e) => {
                tally.refused += 1;
                assert_eq!(
                    s.canonical_files(),
                    before_files,
                    "refused patch changed the files; {label}: {e}"
                );
                assert_eq!(
                    json_of(&s.diagnostics()),
                    before_diags,
                    "refused patch changed the errors; {label}: {e}"
                );
            }
        }
        let files = s.canonical_files();
        let now = json_of(&s.diagnostics());
        assert_same(&now, &from_scratch(&files), &label);
        assert_outline_matches(&mut s, &files, now.len(), &label);
        if !now.is_empty() {
            tally.with_errors += 1;
            if is_careful {
                let sources: Vec<(&str, &str)> = clean
                    .iter()
                    .map(|(path, text)| (path.as_str(), text.as_str()))
                    .collect();
                s = Session::from_sources(&sources).expect("it parsed before");
            }
            continue;
        }
        if step % 3 == 0 {
            let project = reload(&files);
            if check_main(&project).is_none() {
                let expected = built_from_scratch(&project, &signatures(&project.items));
                s.build(out)
                    .map_err(|_| "build refused")
                    .expect("a clean project builds");
                let got = std::fs::read(out).expect("exe");
                assert!(got == expected, "the executables differ; {label}");
                tally.built += 1;
            }
        }
        clean = files;
    }
    tally
}

#[test]
fn incremental_results_equal_checking_the_saved_files_from_scratch() {
    use std::sync::atomic::{AtomicU64, Ordering};
    let cases = common::setting("GRAFT_SERVE_CASES", 150);
    let first = common::first_seed();
    let next = AtomicU64::new(first);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    let dir = temp_dir("props");
    let work = |worker: usize| {
        let out = dir.join(format!("p{worker}.exe"));
        let mut sum = Tally::default();
        loop {
            let seed = next.fetch_add(1, Ordering::Relaxed);
            if seed >= first + cases {
                return sum;
            }
            let t = edit_at_random(seed, &out);
            sum.applied += t.applied;
            sum.refused += t.refused;
            sum.with_errors += t.with_errors;
            sum.built += t.built;
        }
    };
    let mut total = Tally::default();
    std::thread::scope(|scope| {
        let work = &work;
        let workers: Vec<_> = (0..threads)
            .map(|i| {
                std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(scope, move || work(i))
                    .expect("spawn")
            })
            .collect();
        for worker in workers {
            let t = worker.join().expect("a worker found a difference");
            total.applied += t.applied;
            total.refused += t.refused;
            total.with_errors += t.with_errors;
            total.built += t.built;
        }
    });
    let Tally {
        applied,
        refused,
        with_errors,
        built,
    } = total;
    println!("applied {applied}, refused {refused}, states with errors {with_errors}, builds compared {built}");
    assert!(applied > cases * 5, "too few patches applied: {applied}");
    assert!(
        refused > cases / 2,
        "too few refusals to trust the rollback test: {refused}"
    );
    assert!(
        with_errors > cases * 3,
        "too few erroneous states: {with_errors}"
    );
    assert!(built > cases / 2, "too few builds compared: {built}");
}

fn ask(session_lines: &[String]) -> Vec<Json> {
    let mut out = Vec::new();
    serve(Cursor::new(session_lines.join("\n")), &mut out).expect("serve");
    String::from_utf8(out)
        .expect("utf8")
        .lines()
        .map(|l| json::parse(l).expect("each reply is one JSON object"))
        .collect()
}

fn text<'a>(j: &'a Json, key: &str) -> &'a str {
    j.get(key)
        .and_then(Json::as_str)
        .unwrap_or_else(|| panic!("no `{key}` in {j:?}"))
}

#[cfg(windows)]
fn diagnostics(j: &Json) -> &[Json] {
    j.get("diagnostics")
        .and_then(Json::as_arr)
        .expect("diagnostics")
}

#[cfg(windows)]
#[test]
fn an_agent_can_break_fix_build_and_run_through_the_protocol() {
    let dir = temp_dir("loop");
    let source = "fn main() uses io {\n    let total: i64 = 40 + 2;\n    print(total);\n}\n";
    std::fs::write(dir.join("main.gft"), source).expect("write source");
    let path = dir
        .join("main.gft")
        .display()
        .to_string()
        .replace('\\', "\\\\");
    let exe = dir
        .join("main.exe")
        .display()
        .to_string()
        .replace('\\', "\\\\");

    // Read the hash of the body, then add an assignment to an immutable variable.
    let first = ask(&[
        format!("{{\"cmd\":\"open\",\"path\":\"{path}\"}}"),
        "{\"cmd\":\"tree\",\"fn\":\"main\"}".to_string(),
    ]);
    assert_eq!(first[0].get("ok"), Some(&Json::Bool(true)));
    let body_hash = first[1]
        .get("nodes")
        .and_then(Json::as_arr)
        .and_then(|nodes| nodes.iter().find(|n| text(n, "path") == "main/body"))
        .map(|n| text(n, "hash").to_string())
        .expect("body node");
    let break_it = format!(
        "{{\"cmd\":\"patch\",\"patch\":[{{\"op\":\"insert\",\"at\":\"main/body\",\"expect_hash\":\"{body_hash}\",\"index\":1,\"with\":\"total = 5;\"}}]}}"
    );
    let broken = ask(&[
        format!("{{\"cmd\":\"open\",\"path\":\"{path}\"}}"),
        break_it.clone(),
    ]);
    assert_eq!(
        broken[1].get("ok"),
        Some(&Json::Bool(true)),
        "{:?}",
        broken[1]
    );
    assert_eq!(broken[1].get("rechecked"), Some(&Json::Num(1.0)));
    let diag = &diagnostics(&broken[1])[0];
    assert!(
        diag.get("fix").is_some(),
        "the error carries a fix: {diag:?}"
    );

    // Apply the diagnostic's own fix in the same session, then build and run.
    let fix = graft::patch::ops_from_json(diag).expect("fix ops");
    let fix_json: Vec<String> = fix.iter().map(PatchOp::to_json).collect();
    let session = ask(&[
        format!("{{\"cmd\":\"open\",\"path\":\"{path}\"}}"),
        break_it,
        format!("{{\"cmd\":\"patch\",\"patch\":[{}]}}", fix_json.join(",")),
        "{\"cmd\":\"check\"}".to_string(),
        format!("{{\"cmd\":\"build\",\"out\":\"{exe}\"}}"),
        format!("{{\"cmd\":\"build\",\"out\":\"{exe}\"}}"),
        "{\"cmd\":\"save\"}".to_string(),
        "{\"cmd\":\"shutdown\"}".to_string(),
    ]);
    assert_eq!(
        session[2].get("ok"),
        Some(&Json::Bool(true)),
        "{:?}",
        session[2]
    );
    assert!(
        diagnostics(&session[2]).is_empty(),
        "the fix settles the error: {:?}",
        session[2]
    );
    assert_eq!(session[3].get("ok"), Some(&Json::Bool(true)));
    assert_eq!(
        session[4].get("ok"),
        Some(&Json::Bool(true)),
        "{:?}",
        session[4]
    );
    assert_eq!(session[4].get("regenerated"), Some(&Json::Num(1.0)));
    assert_eq!(
        session[5].get("regenerated"),
        Some(&Json::Num(0.0)),
        "unchanged functions are not compiled again"
    );
    assert_eq!(session[6].get("ok"), Some(&Json::Bool(true)));

    let run = std::process::Command::new(dir.join("main.exe"))
        .output()
        .expect("run exe");
    assert_eq!(
        String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n"),
        "5\n"
    );
    let saved = std::fs::read_to_string(dir.join("main.gft")).expect("saved source");
    assert!(
        saved.contains("let mut total: i64 = 40 + 2;") && saved.contains("total = 5;"),
        "{saved}"
    );
}

/// `sort` asks for `X::cmp`, a new entry for `X::default` and `print` for `X::to_string`.
#[test]
fn a_function_that_no_code_names_counts_from_the_edit_that_adds_it() {
    let out = temp_dir("implied").join("implied.exe");
    let main = "struct X { n: i64 }\n\nfn main() {\n    let mut v = [X { n: 2 }, X { n: 1 }];\n    v.sort();\n    let mut m: map<i64, X> = new_map();\n    m[1].n += 1;\n    print(v, m[1].n);\n}\n";
    let mut s = Session::from_sources(&[("main.gft", main)]).expect("parses");
    s.build(&out).map_err(|_| "refused").expect("builds");
    let mut before = std::fs::read(&out).expect("an executable");
    for code in [
        "fn X::cmp(self: &X, o: &X) -> Ordering { o.n.cmp(&self.n) }",
        "fn X::default() -> X { X { n: 40 } }",
        "fn X::to_string(self: &X) -> string { \"<{self.n}>\" }",
    ] {
        let add = format!(
            "[{{\"op\":\"insert\",\"at\":\"\",\"with\":{}}}]",
            json::escape(code)
        );
        let ops = graft::patch::parse_patch(&add).expect("a patch");
        s.patch(&ops).expect("applies");
        s.build(&out).map_err(|_| "refused").expect("builds");
        let kept = std::fs::read(&out).expect("an executable");
        let project = reload(&s.canonical_files());
        let fresh = built_from_scratch(&project, &signatures(&project.items));
        assert!(kept == fresh, "the executables differ after {code}");
        assert!(kept != before, "nothing changed with {code}");
        before = kept;
    }
}

#[test]
fn a_stale_hash_is_refused_and_the_session_keeps_working() {
    let dir = temp_dir("stale");
    std::fs::write(
        dir.join("main.gft"),
        "fn one() -> i64 {\n    return 1;\n}\n",
    )
    .expect("write");
    let path = dir
        .join("main.gft")
        .display()
        .to_string()
        .replace('\\', "\\\\");
    let replies = ask(&[
        format!("{{\"cmd\":\"open\",\"path\":\"{path}\"}}"),
        "{\"cmd\":\"patch\",\"patch\":[{\"op\":\"replace\",\"at\":\"one/body/0/value\",\"expect_hash\":\"0000000000000000\",\"with\":\"2\"}]}".to_string(),
        "{\"cmd\":\"print\",\"fn\":\"one\"}".to_string(),
        "not json".to_string(),
        "{\"cmd\":\"tree\",\"fn\":\"missing\"}".to_string(),
    ]);
    assert_eq!(replies[1].get("ok"), Some(&Json::Bool(false)));
    assert!(
        text(&replies[1], "error").contains("E0902"),
        "{:?}",
        replies[1]
    );
    assert_eq!(text(&replies[2], "text"), "fn one() -> i64 { 1 }\n");
    assert_eq!(replies[3].get("ok"), Some(&Json::Bool(false)));
    assert_eq!(replies[4].get("ok"), Some(&Json::Bool(false)));
}

#[test]
fn a_function_can_be_reached_by_position_when_two_share_a_name() {
    let mut s = Session::from_sources(&[(
        "main.gft",
        "fn a() -> i64 {\n    return 1;\n}\n\nfn a() -> i64 {\n    return 2;\n}\n",
    )])
    .expect("parses");
    assert_eq!(s.diagnostics().len(), 1, "the second one is a duplicate");
    assert_eq!(s.text("a").as_deref(), Some("fn a() -> i64 { 1 }\n"));
    assert_eq!(s.text("#1").as_deref(), Some("fn a() -> i64 { 2 }\n"));
    assert_eq!(s.text("#2"), None, "past the end");
    assert!(s.tree("#7").is_none());

    // Renaming the second one through its position leaves the first alone.
    let nodes = s.tree("#1").expect("tree");
    let rename = PatchOp {
        op: "replace".to_string(),
        at: "#1".to_string(),
        expect_hash: Some(nodes[0].hash.clone()),
        expect_item: None,
        index: None,
        with: Some("fn b() -> i64 {\n    return 2;\n}\n".to_string()),
    };
    s.patch(&[rename]).expect("renamed");
    assert!(s.diagnostics().is_empty(), "no duplicate any more");
    assert_eq!(s.text("a").as_deref(), Some("fn a() -> i64 { 1 }\n"));
    assert_eq!(s.text("b").as_deref(), Some("fn b() -> i64 { 2 }\n"));

    // A reference past the end is refused and changes nothing.
    let bad = PatchOp {
        op: "delete".to_string(),
        at: "#9".to_string(),
        expect_hash: Some("0000000000000000".to_string()),
        expect_item: None,
        index: None,
        with: None,
    };
    assert!(s.patch(&[bad]).is_err());
    assert_eq!(s.functions(), 2);
}

#[test]
fn the_outline_and_the_syntax_check_answer_without_touching_the_project() {
    let dir = temp_dir("outline");
    std::fs::write(
        dir.join("main.gft"),
        "fn one() -> i64 {\n    return 1;\n}\n\n// two\nfn two() -> i64 {\n    return one() + zzz;\n}\n",
    )
    .expect("write");
    let path = dir.display().to_string().replace('\\', "\\\\");
    let r = ask(&[
        format!("{{\"cmd\":\"open\",\"path\":\"{path}\"}}"),
        "{\"cmd\":\"outline\"}".to_string(),
        "{\"cmd\":\"parse\",\"text\":\"fn f( {\"}".to_string(),
        "{\"cmd\":\"parse\",\"text\":\"fn f() {\\n}\"}".to_string(),
        "{\"cmd\":\"parse\",\"text\":\"fn f() {\\n    let x = ;\\n}\"}".to_string(),
    ]);
    let fns = r[1]
        .get("functions")
        .and_then(Json::as_arr)
        .expect("functions");
    assert_eq!(fns.len(), 2);
    let num = |j: &Json, k: &str| j.get(k).and_then(Json::as_usize).expect("number");
    assert_eq!((num(&fns[0], "line"), num(&fns[0], "lines")), (1, 1));
    assert_eq!(text(&fns[1], "name"), "two");
    assert_eq!(
        (
            num(&fns[1], "line"),
            num(&fns[1], "lines"),
            num(&fns[1], "errors")
        ),
        (3, 2, 1),
        "the comment belongs to the function, and the error is counted"
    );
    assert_eq!(fns[1].get("duplicate"), Some(&Json::Bool(false)));
    assert_eq!(text(&fns[0], "kind"), "fn");

    assert_eq!(r[2].get("ok"), Some(&Json::Bool(false)));
    assert_eq!(text(&r[2], "code"), "E0002");
    let start = r[2].get("span").and_then(|s| s.get("start")).expect("span");
    assert_eq!((num(start, "line"), num(start, "col")), (1, 7));
    assert_eq!(r[3].get("ok"), Some(&Json::Bool(true)));
    let start = r[4].get("span").and_then(|s| s.get("start")).expect("span");
    assert_eq!(
        num(start, "line"),
        2,
        "positions are relative to the snippet"
    );
}

#[cfg(windows)]
#[test]
fn run_builds_runs_and_keeps_a_runaway_program_in_check() {
    let dir = temp_dir("run");
    let open = |src: &str| {
        std::fs::write(dir.join("main.gft"), src).expect("write");
        let path = dir
            .join("main.gft")
            .display()
            .to_string()
            .replace('\\', "\\\\");
        format!("{{\"cmd\":\"open\",\"path\":\"{path}\"}}")
    };
    let num = |j: &Json, k: &str| j.get(k).and_then(Json::as_usize);

    let ok = ask(&[
        open("fn main() uses io {\n    print(40 + 2);\n}\n"),
        "{\"cmd\":\"run\"}".to_string(),
    ]);
    assert_eq!(ok[1].get("ok"), Some(&Json::Bool(true)), "{:?}", ok[1]);
    assert_eq!(text(&ok[1], "stdout").replace("\r\n", "\n"), "42\n");
    assert_eq!(ok[1].get("exit"), Some(&Json::Num(0.0)));
    assert_eq!(ok[1].get("timed_out"), Some(&Json::Bool(false)));

    let trap = ask(&[
        open("fn f(a: i64) -> i64 {\n    return 1 / a;\n}\n\nfn main() uses io {\n    print(f(0));\n}\n"),
        "{\"cmd\":\"run\"}".to_string(),
    ]);
    assert_eq!(
        trap[1].get("exit"),
        Some(&Json::Num(101.0)),
        "a trap is reported, not hidden"
    );

    let broken = ask(&[
        open("fn main() uses io {\n    print(nope);\n}\n"),
        "{\"cmd\":\"run\"}".to_string(),
    ]);
    assert_eq!(broken[1].get("ok"), Some(&Json::Bool(false)));
    assert_eq!(
        num(&broken[1], "errors"),
        Some(1),
        "nothing runs while there are errors"
    );

    let forever = ask(&[
        open("fn main() uses io {\n    while true {\n    }\n}\n"),
        "{\"cmd\":\"run\",\"timeout_ms\":300}".to_string(),
    ]);
    assert_eq!(
        forever[1].get("timed_out"),
        Some(&Json::Bool(true)),
        "{:?}",
        forever[1]
    );
    assert_eq!(forever[1].get("exit"), Some(&Json::Null));

    // On a busy machine the program can need longer until it has written enough.
    let mut chatty = Vec::new();
    for limit in [2000, 20000] {
        chatty = ask(&[
            open("fn main() uses io {\n    while true {\n        print(1234567);\n    }\n}\n"),
            format!("{{\"cmd\":\"run\",\"timeout_ms\":{limit}}}"),
        ]);
        if chatty[1].get("truncated") == Some(&Json::Bool(true)) {
            break;
        }
    }
    assert_eq!(chatty[1].get("truncated"), Some(&Json::Bool(true)));
    assert!(text(&chatty[1], "stdout").len() <= 64 * 1024);
}

#[cfg(windows)]
fn run_exe(path: &std::path::Path) -> String {
    let out = std::process::Command::new(path).output().expect("run exe");
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

#[cfg(windows)]
fn exe_from_scratch(session: &Session) -> Vec<u8> {
    let project = reload(&session.canonical_files());
    built_from_scratch(&project, &signatures(&project.items))
}

#[cfg(windows)]
#[test]
fn changing_a_struct_recompiles_functions_whose_text_did_not_change() {
    let source = "struct Pt {\n    x: i64,\n    y: i64,\n}\n\n\
        fn mk(a: i64, b: i64) -> Pt {\n    return Pt { x: a, y: b };\n}\n\n\
        fn first(p: Pt) -> i64 {\n    return p.x;\n}\n\n\
        fn main() uses io {\n    let p = mk(1, 2);\n    print(first(p));\n    print(p.y);\n}\n";
    let mut s = Session::from_sources(&[("main.gft", source)]).expect("parses");
    assert!(s.diagnostics().is_empty());
    // A program that has just run may be in use by a scanner, so each has its own file.
    let dir = temp_dir("struct-layout");
    let out = dir.join("before.exe");

    s.build(&out).map_err(|_| "build refused").expect("builds");
    assert_eq!(run_exe(&out), "1\n2\n");
    assert_eq!(std::fs::read(&out).expect("exe"), exe_from_scratch(&s));
    let again = s
        .build(&dir.join("again.exe"))
        .map_err(|_| "build refused")
        .expect("builds");
    assert_eq!(again.regenerated, 0, "nothing changed, nothing is compiled");

    // Reorder the fields: `first` keeps its text but now reads `p.x` from a
    // different position, so its cached code must not survive.
    let hash = |s: &Session, name: &str| s.tree(name).expect("item")[0].hash.clone();
    let ops = [
        op(
            "replace",
            "Pt",
            Some(&hash(&s, "Pt")),
            None,
            Some("struct Pt {\n    y: i64,\n    x: i64,\n}\n"),
        ),
        op(
            "replace",
            "mk",
            Some(&hash(&s, "mk")),
            None,
            Some("fn mk(a: i64, b: i64) -> Pt {\n    return Pt { y: b, x: a };\n}\n"),
        ),
    ];
    s.patch(&ops).expect("patch applies");
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    let out = dir.join("after.exe");
    let rebuilt = s.build(&out).map_err(|_| "build refused").expect("builds");
    assert_eq!(rebuilt.regenerated, 3, "every function sees the new layout");
    assert_eq!(run_exe(&out), "1\n2\n");
    assert_eq!(std::fs::read(&out).expect("exe"), exe_from_scratch(&s));

    // A struct edit that breaks a literal is an error, not a stale build.
    let hash_pt = hash(&s, "Pt");
    s.patch(&[op(
        "replace",
        "Pt",
        Some(&hash_pt),
        None,
        Some("struct Pt {\n    x: i64,\n    y: i64,\n    z: i64,\n}\n"),
    )])
    .expect("patch applies");
    assert!(
        !s.diagnostics().is_empty(),
        "the literal in `mk` lacks a field now"
    );
    assert!(s.build(&out).is_err(), "a project with errors is not built");

    // Removing and adding a struct must leave exactly the errors a fresh check finds.
    let hash_pt = hash(&s, "Pt");
    s.patch(&[op("delete", "Pt", Some(&hash_pt), None, None)])
        .expect("patch applies");
    let after_delete = json_of(&s.diagnostics());
    assert!(
        after_delete.iter().any(|d| d.contains("E0504")),
        "`first` and `mk` mention a struct that is gone: {after_delete:?}"
    );
    assert_eq!(after_delete, from_scratch(&s.canonical_files()));
    s.patch(&[op(
        "insert",
        "",
        None,
        Some(0),
        Some("struct Pt {\n    y: i64,\n    x: i64,\n}\n"),
    )])
    .expect("patch applies");
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    assert_eq!(
        json_of(&s.diagnostics()),
        from_scratch(&s.canonical_files())
    );
    s.build(&out).map_err(|_| "build refused").expect("builds");
    assert_eq!(run_exe(&out), "1\n2\n");
    assert_eq!(std::fs::read(&out).expect("exe"), exe_from_scratch(&s));
}

/// The first item of a name is its definition: a function added in front of a
/// struct of the same name, removed again, or renamed away, changes what every
/// use of the struct's type means.
#[test]
fn a_function_sharing_a_struct_name_changes_what_the_name_means() {
    let source = "struct Pt {\n    x: i64,\n    y: i64,\n}\n\n\
        fn mk(a: i64) -> Pt {\n    return Pt { x: a, y: a };\n}\n\n\
        fn first(p: Pt) -> i64 {\n    return p.x;\n}\n";
    let mut s = Session::from_sources(&[("main.gft", source)]).expect("parses");
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    let agrees = |s: &mut Session, step: &str| {
        assert_eq!(
            json_of(&s.diagnostics()),
            from_scratch(&s.canonical_files()),
            "{step}"
        );
    };

    s.patch(&[op(
        "insert",
        "",
        None,
        Some(0),
        Some("fn Pt() uses io {\n    print(1);\n}\n"),
    )])
    .expect("patch applies");
    agrees(&mut s, "function added in front of the struct");
    assert!(
        json_of(&s.diagnostics())
            .iter()
            .any(|d| d.contains("unknown type `Pt`")),
        "the struct lost its name to the function: {:?}",
        s.diagnostics()
    );

    let hash_fn = s.tree("Pt").expect("item")[0].hash.clone();
    s.patch(&[op("delete", "Pt", Some(&hash_fn), None, None)])
        .expect("patch applies");
    agrees(&mut s, "function removed again");
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());

    s.patch(&[op(
        "insert",
        "",
        None,
        Some(0),
        Some("fn Other() uses io {\n    print(1);\n}\n"),
    )])
    .expect("patch applies");
    let hash_other = s.tree("Other").expect("item")[0].hash.clone();
    s.patch(&[op(
        "replace",
        "Other",
        Some(&hash_other),
        None,
        Some("fn Pt() uses io {\n    print(1);\n}\n"),
    )])
    .expect("patch applies");
    agrees(&mut s, "function renamed onto the struct's name");
    assert!(!s.diagnostics().is_empty());

    let hash_fn = s.tree("Pt").expect("item")[0].hash.clone();
    s.patch(&[op(
        "replace",
        "Pt",
        Some(&hash_fn),
        None,
        Some("fn Other() uses io {\n    print(1);\n}\n"),
    )])
    .expect("patch applies");
    agrees(&mut s, "function renamed away from the struct's name");
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
}

#[test]
fn the_outline_tells_structs_from_functions_and_keeps_their_lines() {
    let dir = temp_dir("outline-structs");
    std::fs::write(
        dir.join("main.gft"),
        "// the point\nstruct Pt {\n    x: i64,\n    y: i64,\n}\n\nfn one() -> i64 {\n    return 1;\n}\n",
    )
    .expect("write");
    let path = dir.display().to_string().replace('\\', "\\\\");
    let r = ask(&[
        format!("{{\"cmd\":\"open\",\"path\":\"{path}\"}}"),
        "{\"cmd\":\"outline\"}".to_string(),
    ]);
    let items = r[1]
        .get("functions")
        .and_then(Json::as_arr)
        .expect("functions");
    assert_eq!(items.len(), 2);
    assert_eq!(text(&items[0], "name"), "Pt");
    assert_eq!(text(&items[0], "kind"), "struct");
    assert_eq!(text(&items[1], "kind"), "fn");
    let line = |j: &Json| j.get("line").and_then(Json::as_usize).expect("line");
    let lines = |j: &Json| j.get("lines").and_then(Json::as_usize).expect("lines");
    assert_eq!((line(&items[0]), lines(&items[0])), (1, 2));
    assert_eq!((line(&items[1]), lines(&items[1])), (4, 1));
}
