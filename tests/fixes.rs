//! Every fix that is offered can be applied and takes the error away it is for, in
//! programs that somebody spoiled.

mod common;

use graft::diag::Diagnostic;
use graft::patch::PatchOp;
use graft::repair::repair;
use graft::serve::{Session, TreeNode};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn op(kind: &str, at: &str, hash: &str, with: Option<String>) -> PatchOp {
    PatchOp {
        op: kind.into(),
        at: at.into(),
        expect_hash: Some(hash.into()),
        expect_item: None,
        index: None,
        with,
    }
}

fn is_expr(k: &str) -> bool {
    matches!(
        k,
        "int"
            | "float"
            | "bool"
            | "str"
            | "char"
            | "var"
            | "unary"
            | "binary"
            | "call"
            | "index"
            | "field"
            | "array"
            | "struct_lit"
            | "ref"
            | "try"
    )
}
fn is_stmt(k: &str) -> bool {
    matches!(
        k,
        "let"
            | "let_mut"
            | "assign"
            | "assign_index"
            | "if"
            | "match"
            | "while"
            | "for_range"
            | "for_each"
            | "return"
            | "expr_stmt"
    )
}

fn typo(r: &mut Rng, w: &str) -> String {
    let mut c: Vec<char> = w.chars().collect();
    let letters: Vec<usize> = (0..c.len())
        .filter(|i| c[*i].is_ascii_alphabetic())
        .collect();
    if letters.is_empty() {
        return w.to_string();
    }
    let i = letters[r.below(letters.len())];
    match r.below(3) {
        0 if letters.len() > 2 => {
            c.remove(i);
        }
        1 => c.insert(i, 'q'),
        _ => c[i] = 'q',
    }
    c.into_iter().collect()
}

/// The text of a node, by asking for the function around it is too coarse, so the
/// mutations work on names and on whole small expressions.
fn mutate(r: &mut Rng, s: &Session, names: &[String]) -> Option<PatchOp> {
    let f = &names[r.below(names.len())];
    let nodes = s.tree(f)?;
    let pick = |r: &mut Rng, ok: &dyn Fn(&TreeNode) -> bool| -> Option<usize> {
        let hits: Vec<usize> = (0..nodes.len()).filter(|i| ok(&nodes[*i])).collect();
        (!hits.is_empty()).then(|| hits[r.below(hits.len())])
    };
    let simple = |n: &TreeNode| matches!(n.kind, "int" | "var" | "float" | "bool");
    match r.below(14) {
        0 | 1 => {
            let n = &nodes[pick(r, &|n| n.kind == "var")?];
            Some(op("replace", &n.path, &n.hash, Some(typo(r, &n.value))))
        }
        2 => {
            // An expression in the place of another one.
            let n = &nodes[pick(r, &|n| is_expr(n.kind))?];
            let m = &nodes[pick(r, &simple)?];
            Some(op("replace", &n.path, &n.hash, Some(m.value.clone())))
        }
        3 => {
            let n = &nodes[pick(r, &|n| n.kind == "var")?];
            let how = ["&", "&mut ", "-", "!"][r.below(4)];
            Some(op(
                "replace",
                &n.path,
                &n.hash,
                Some(format!("{how}{}", n.value)),
            ))
        }
        4 => {
            // `clone(x)` to `x`.
            let i = pick(r, &|n| {
                n.kind == "call"
                    && matches!(
                        n.value.as_str(),
                        "clone" | "to_f64" | "to_i64" | "to_string"
                    )
            })?;
            let arg = nodes
                .iter()
                .find(|m| m.path == format!("{}/0", nodes[i].path) && m.kind == "var")?;
            Some(op(
                "replace",
                &nodes[i].path,
                &nodes[i].hash,
                Some(arg.value.clone()),
            ))
        }
        5 => {
            let n = &nodes[pick(r, &|n| is_stmt(n.kind))?];
            Some(op("delete", &n.path, &n.hash, None))
        }
        6 => {
            let i = pick(r, &|n| n.kind == "effects")?;
            Some(op(
                "replace",
                &nodes[i].path,
                &nodes[i].hash,
                Some(String::new()),
            ))
        }
        7 => {
            let n = &nodes[pick(r, &|n| n.kind == "type" && n.value != "_")?];
            let t = [
                "usize",
                "String",
                "Vec<u8>",
                "&str",
                "HashMap<String, int>",
                "Option<String>",
                "i64",
                "&vec<string>",
                "f64",
                "&mut i64",
                "Result<i64>",
            ][r.below(11)];
            Some(op("replace", &n.path, &n.hash, Some(t.to_string())))
        }
        8 => {
            let n = &nodes[pick(r, &|n| {
                n.kind == "str" || n.kind == "int" || n.kind == "char"
            })?];
            let t = [
                "\"a\"",
                "\"n is {x}\"",
                "\"{ \"",
                "'a'",
                "1.5",
                "7",
                "None",
                "true",
                "\"\"",
            ][r.below(9)];
            Some(op("replace", &n.path, &n.hash, Some(t.to_string())))
        }
        9 => {
            let n = &nodes[pick(r, &|n| is_expr(n.kind))?];
            let m = &nodes[pick(r, &|n| n.kind == "var")?].value;
            let t = [
                format!("println({m})"),
                format!("Some({m})"),
                format!("{m}.iter()"),
                format!("{m}.push_str(\"a\")"),
                format!("isalnum({m})"),
                format!("{m}.charAt(0)"),
                format!("{m} + 1"),
                format!("{m} + 1.5"),
                format!("{m} + \"a\""),
                format!("{m}[0]"),
                format!("{m}?"),
                format!("{m}.unwrap()"),
                format!("{m} == \"a\""),
                format!("print_text(\"{{}}\", {m})"),
                format!("push({m}, 1)"),
            ];
            Some(op(
                "replace",
                &n.path,
                &n.hash,
                Some(t[r.below(t.len())].clone()),
            ))
        }
        10 | 11 => {
            // Another variable of the function.
            let n = &nodes[pick(r, &|n| n.kind == "var")?];
            let m = &nodes[pick(r, &|n| n.kind == "var")?];
            Some(op("replace", &n.path, &n.hash, Some(m.value.clone())))
        }
        _ => {
            let i = pick(r, &|n| n.kind == "block")?;
            let m = &nodes[pick(r, &|n| n.kind == "var")?].value;
            let t = [
                format!("{m} = {m};"),
                format!("let zz = {m};"),
                format!("let zz = &{m};"),
                format!("for q in {m} {{ print(q); }}"),
                format!("{m}.push(1);"),
                format!("push(&mut {m}, \"a\");"),
                format!("match {m} {{ Some(q) => print(q), None => {{}} }}"),
            ];
            let mut o = op(
                "insert",
                &nodes[i].path,
                &nodes[i].hash,
                Some(t[r.below(t.len())].clone()),
            );
            o.index = Some(0);
            Some(o)
        }
    }
}

fn sources() -> Vec<(String, Vec<(String, String)>)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    let mut add_dir = |dir: &str| {
        for e in std::fs::read_dir(root.join(dir)).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if p.extension().is_some_and(|x| x == "gft") {
                out.push((
                    name,
                    vec![("main.gft".to_string(), std::fs::read_to_string(&p).unwrap())],
                ));
            } else if p.is_dir() {
                let mut files: Vec<(String, String)> = std::fs::read_dir(&p)
                    .unwrap()
                    .map(|f| f.unwrap().path())
                    .filter(|f| f.extension().is_some_and(|x| x == "gft"))
                    .map(|f| {
                        (
                            f.file_name().unwrap().to_string_lossy().to_string(),
                            std::fs::read_to_string(&f).unwrap(),
                        )
                    })
                    .collect();
                files.sort();
                if !files.is_empty() {
                    out.push((name, files));
                }
            }
        }
    };
    add_dir("tests/programs");
    add_dir("samples");
    out.sort();
    out
}

fn open(files: &[(String, String)]) -> Session {
    let v: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    Session::from_sources(&v)
        .map_err(|d| format!("{d:?}"))
        .expect("parses")
}

fn key(d: &Diagnostic) -> (String, String) {
    (d.code.clone(), d.message.clone())
}

/// What is wrong with a fix, if anything is.
fn no_good(files: &[(String, String)], d: &Diagnostic, before: &[Diagnostic]) -> Option<String> {
    let fix = d.fix.as_ref()?;
    let ops: Vec<String> = fix.patch.iter().map(PatchOp::to_json).collect();
    let about = format!("{} -> {} {}", d.message, fix.description, ops.join(","));
    let mut s = open(files);
    if let Err(why) = s.patch(&fix.patch) {
        return Some(format!("is refused, {why}: {about}"));
    }
    // It may bring out the same error at another place, such as around the one it repaired.
    let in_place = fix.patch.iter().all(|o| o.op == "replace");
    let after = s.diagnostics();
    if in_place && !after.iter().any(|x| key(x) == key(d) && x.node == d.node) {
        return None;
    }
    let count = |all: &[Diagnostic]| all.iter().filter(|x| key(x) == key(d)).count();
    (count(&after) >= count(before)).then(|| format!("does not help: {about}"))
}

#[test]
fn every_fix_can_be_applied_and_takes_its_error_away() {
    let cases = common::setting("GRAFT_FIX_CASES", 25);
    let first = common::first_seed();
    let mut offered = 0;
    for (name, files) in sources() {
        let base = open(&files).canonical_files();
        for case in first + 1..=first + cases {
            let mut r = Rng(case.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ name.len() as u64);
            let mut s = open(&base);
            let names: Vec<String> = s.names().map(str::to_string).collect();
            for _ in 0..1 + r.below(2) {
                if let Some(o) = mutate(&mut r, &s, &names) {
                    let _ = s.patch(&[o]);
                }
            }
            let (found, spoiled) = (s.diagnostics(), s.canonical_files());
            offered += found.iter().filter(|d| d.fix.is_some()).count();
            let bad = found.iter().find_map(|d| no_good(&spoiled, d, &found));
            if let Some(why) = bad {
                panic!("{name} case {case}: {why}\n{}", spoiled[0].1);
            }
            // It comes to an end.
            repair(&mut s);
        }
    }
    assert!(
        offered > cases as usize,
        "only {offered} fixes were offered"
    );
}
