//! After any number of patches a session reports and builds what a new check of the same
//! text does, whatever names stand for: functions of other modules, variables that shadow
//! them, constants, type parameters.

mod common;

use std::cell::Cell;

use graft::build;
use graft::check::{check_main, check_project, signatures};
use graft::diag::Diagnostic;
use graft::link::Os;
use graft::parser::parse_in;
use graft::patch::PatchOp;
use graft::printer;
use graft::project::{file_names, module_of_path, Project, SourceFile};
use graft::repair::repair;
use graft::serve::Session;

struct Rng(Cell<u64>);
impl Rng {
    fn next(&self) -> u64 {
        let mut x = self.0.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0.set(x);
        x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }
    fn below(&self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pct(&self, p: usize) -> bool {
        self.below(100) < p
    }
    fn pick<'a, T: ?Sized>(&self, xs: &[&'a T]) -> &'a T {
        xs[self.below(xs.len())]
    }
}

const FILES: &[&str] = &["main.gft", "a.gft", "b.gft", "n/x.gft", "n/b/z.gft"];
const FNS: &[&str] = &["fa", "fb", "trim", "b", "area", "c0", "grow", "size"];
const MODS: &[&str] = &["", "", "a::", "b::", "n::", "n::b::"];
const LOCALS: &[&str] = &["x", "fa", "fb", "c0", "y"];

/// Programs with fewer errors, more of which get built.
fn calm() -> bool {
    std::env::var("GRAFT_SESSION_CALM").is_ok()
}

fn callee(r: &Rng) -> String {
    if calm() && r.pct(80) {
        return format!("{}fa", r.pick(MODS));
    }
    format!("{}{}", r.pick(MODS), r.pick(FNS))
}

fn expr(r: &Rng, depth: usize) -> String {
    if depth == 0 {
        return match r.below(6) {
            0 => r.below(9).to_string(),
            1 => format!("{}c0", r.pick(MODS)),
            2 => format!("{}C1", r.pick(MODS)),
            _ => "x".to_string(),
        };
    }
    let d = depth - 1;
    match r.below(14) {
        0..=3 => format!("{}({})", callee(r), expr(r, d)),
        4 | 5 => format!("({}).{}()", expr(r, d), r.pick(FNS)),
        6 => format!("{} + {}", expr(r, d), expr(r, d)),
        7 => format!(
            "{}P {{ v: {} }}.{}()",
            r.pick(MODS),
            expr(r, d),
            r.pick(&["size", "area", "grow"])
        ),
        8 => format!(
            "{}P {{ v: {} }}.{}()",
            r.pick(MODS),
            expr(r, d),
            r.pick(FNS)
        ),
        9 => format!(
            "match {} {{ {} => {}, _ => {} }}",
            expr(r, d),
            r.pick(&["c0", "C1", "a::c0", "3", "b::C1", "z"]),
            r.pick(&["c0", "x", "1", "z"]),
            expr(r, d)
        ),
        10 => format!("call({}, {})", callee(r), expr(r, d)),
        11 => format!("same({})", expr(r, d)),
        12 => format!("a::same({})", expr(r, d)),
        _ => format!(
            "if {} > 2 {{ {} }} else {{ {} }}",
            expr(r, d),
            expr(r, d),
            expr(r, d)
        ),
    }
}

fn stmt(r: &Rng) -> String {
    let kind = if calm() {
        [0, 1, 1, 1, 5, 8][r.below(6)]
    } else {
        r.below(9)
    };
    match kind {
        0 => format!("let {} = {};", r.pick(LOCALS), expr(r, 1)),
        1 | 2 => format!("let {} = {};", r.pick(&["fa", "fb", "area"]), callee(r)),
        3 => {
            format!("let mut y = {}; y = y + 1;", expr(r, 1))
                .split("; ")
                .next()
                .unwrap()
                .to_string()
                + ";"
        }
        4 => format!("if {} == 1 {{ return {}; }}", expr(r, 1), expr(r, 1)),
        5 => format!("for c0 in 0..2 {{ let k = {}; }}", expr(r, 1)),
        6 => "print(x);".to_string(),
        7 => format!("let s = \"{{x}} {}\";", r.below(5)),
        _ => format!("let k = {};", expr(r, 2)),
    }
}

fn item(r: &Rng, name: Option<&str>) -> String {
    let n = name.unwrap_or_else(|| r.pick(FNS));
    let kind = if calm() {
        [0, 6, 7, 8, 9, 14, 14, 14, 14, 14, 14, 14, 3, 4][r.below(14)]
    } else {
        r.below(20)
    };
    match kind {
        0 => format!("const {}: i64 = {};\n", r.pick(&["c0", "C1"]), r.pick(&["3", "4", "C1 + 1", "a::C1", "b::c0 + 2"])),
        1 => "struct P {\n    v: i64,\n}\n".to_string(),
        2 => "struct P {\n    w: i64,\n    v: i64,\n}\n".to_string(),
        3 if r.pct(50) => format!("fn {n}(p: &mut option<{}P>) -> i64 {{\n    match p {{\n        some(q) => return q.{}(),\n        none => return 0,\n    }}\n}}\n", r.pick(MODS), r.pick(&["grow", "size", "area"])),
        3 => format!("fn {n}(p: &mut {}P) -> i64 {{\n    p.v += {};\n    return p.v;\n}}\n", r.pick(MODS), r.below(50)),
        4 => format!("fn {n}(p: &{}P) -> i64 {{\n    return p.v + {};\n}}\n", r.pick(MODS), r.below(50)),
        5 => format!("fn {n}(s: string) -> i64 {{\n    return len(s) + {};\n}}\n", r.below(50)),
        6 => "fn same<T>(x: T) -> T {\n    return x;\n}\n".to_string(),
        7 => format!("fn same<T>(x: &T) -> T {{\n    let k = {};\n    return clone(x);\n}}\n", r.below(50)),
        8 => "fn call(f: fn(i64) -> i64, x: i64) -> i64 {\n    return f(x);\n}\n".to_string(),
        9 => "fn call<T>(f: fn(T) -> T, x: T) -> T {\n    return f(x);\n}\n".to_string(),
        10 => format!("fn {n}(x: i64) -> i64 uses io {{\n    print(x);\n    return x;\n}}\n"),
        11 => format!("fn {n}(x: i64) -> option<i64> {{\n    return some(x);\n}}\n"),
        12 => format!("enum E {{\n    {},\n    Q(i64),\n}}\n", r.pick(&["c0", "V"])),
        13 => format!("fn {n}(x: i64, y: i64) -> i64 {{\n    return x + y;\n}}\n"),
        _ => {
            let more = if r.pct(40) { format!("    {}\n", stmt(r)) } else { String::new() };
            format!("fn {n}(x: i64) -> i64 {{\n{more}    return {};\n}}\n", expr(r, 2))
        }
    }
}

fn start(r: &Rng) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let turn = r.below(FILES.len());
    for f in FILES.iter().cycle().skip(turn).take(FILES.len()) {
        let mut t = String::new();
        if *f != "main.gft" && r.pct(60) {
            t.push_str("struct P {\n    v: i64,\n}\n\n");
            if r.pct(70) {
                t.push_str(&format!(
                    "fn {}(p: &P) -> i64 {{\n    return p.v + {};\n}}\n\n",
                    r.pick(&["area", "grow", "size", "b"]),
                    r.below(1000)
                ));
            }
            if r.pct(40) {
                t.push_str(&format!(
                    "fn {}(p: &mut P) -> i64 {{\n    p.v += {};\n    return p.v;\n}}\n\n",
                    r.pick(&["grow", "size"]),
                    r.below(1000)
                ));
            }
        }
        if *f == "main.gft" {
            t.push_str("fn main() uses io {\n    let x = 5;\n    print(fa(x));\n    print(a::fa(x));\n    print(n::fa(x));\n}\n\n");
            t.push_str("fn call(f: fn(i64) -> i64, x: i64) -> i64 {\n    return f(x);\n}\n\n");
            t.push_str("fn same<T>(x: T) -> T {\n    return x;\n}\n\n");
            t.push_str(
                "const c0: i64 = 3;\n\nconst C1: i64 = 7;\n\nstruct P {\n    v: i64,\n}\n\n",
            );
        }
        for (i, n) in ["fa", "fb", "b", "area"].iter().enumerate() {
            if *f == "main.gft" || i == 0 || r.pct(40) {
                t.push_str(&format!(
                    "fn {n}(x: i64) -> i64 {{\n    return x + {};\n}}\n\n",
                    r.below(1000)
                ));
            }
        }
        out.push((f.to_string(), t));
    }
    out
}

fn reload(files: &[(String, String)]) -> Project {
    let mut sources = Vec::new();
    let mut items = Vec::new();
    for (k, (path, text)) in files.iter().enumerate() {
        let module = module_of_path(path).expect("a module");
        let parsed = parse_in(text, k as u32, &module).expect("canonical text must parse");
        assert_eq!(
            &printer::print_items(parsed.items.iter(), &parsed.end_comments, &module),
            text
        );
        sources.push(SourceFile::new(path.clone(), text.clone()));
        items.extend(parsed.items);
    }
    Project {
        files: sources,
        items,
    }
}

fn json_of(d: &[Diagnostic]) -> Vec<String> {
    d.iter().map(Diagnostic::to_json).collect()
}

fn op(
    kind: &str,
    at: &str,
    hash: Option<String>,
    index: Option<usize>,
    with: Option<String>,
) -> PatchOp {
    PatchOp {
        op: kind.into(),
        at: at.into(),
        expect_hash: hash,
        expect_item: None,
        index,
        with,
    }
}

fn edit(r: &Rng, s: &Session) -> Option<PatchOp> {
    let count = s.functions();
    if r.below(10) < 2 || count == 0 {
        let index = r.pct(60).then(|| r.below(count + 1));
        return Some(op("insert", "", None, index, Some(item(r, None))));
    }
    let at = format!("#{}", r.below(count));
    let nodes = s.tree(&at)?;
    let own = nodes[0].path.clone();
    let path = |p: &str| format!("{at}{}", &p[own.len()..]);
    let short = own.rsplit("::").next().unwrap_or(&own).to_string();
    if short == "main" && r.pct(70) {
        return None;
    }
    let find = |f: &dyn Fn(&str) -> bool| -> Option<&graft::serve::TreeNode> {
        let hits: Vec<_> = nodes.iter().filter(|n| f(n.kind)).collect();
        (!hits.is_empty()).then(|| hits[r.below(hits.len())])
    };
    match r.below(12) {
        0 => Some(op("delete", &at, Some(nodes[0].hash.clone()), None, None)),
        1..=3 => {
            let name = r.pct(75).then_some(short.as_str());
            Some(op(
                "replace",
                &at,
                Some(nodes[0].hash.clone()),
                None,
                Some(item(r, name)),
            ))
        }
        4..=6 => {
            let n = find(&|k| k == "block")?;
            Some(op(
                "insert",
                &path(&n.path),
                Some(n.hash.clone()),
                Some(0),
                Some(stmt(r)),
            ))
        }
        7 => {
            let n = find(&|k| matches!(k, "let" | "arm" | "for_range" | "let_mut" | "param"))?;
            Some(op(
                "delete",
                &path(&n.path),
                Some(n.hash.clone()),
                None,
                None,
            ))
        }
        8 => {
            let n = find(&|k| k == "params")?;
            let p = format!(
                "{}: {}",
                r.pick(LOCALS),
                r.pick(&["i64", "fn(i64) -> i64", "P", "a::P"])
            );
            Some(op(
                "insert",
                &path(&n.path),
                Some(n.hash.clone()),
                None,
                Some(p),
            ))
        }
        _ => {
            let n = find(&|k| matches!(k, "int" | "var" | "call" | "binary" | "field"))?;
            Some(op(
                "replace",
                &path(&n.path),
                Some(n.hash.clone()),
                None,
                Some(expr(r, 1)),
            ))
        }
    }
}

fn run(seed: u64, out: &std::path::Path) -> Result<(), String> {
    let r = Rng(Cell::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1));
    let files = start(&r);
    let open = |files: &[(String, String)]| {
        let v: Vec<(&str, &str)> = files
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        Session::from_sources(&v).map_err(|d| format!("{d:?}"))
    };
    let mut s = open(&files)?;
    let mut clean = s.canonical_files();
    let mut history: Vec<String> = Vec::new();
    let mut bad_steps = 0;
    for step in 0..40 {
        let fixes: Vec<Vec<PatchOp>> = s
            .diagnostics()
            .iter()
            .filter_map(|d| d.fix.as_ref().map(|f| f.patch.clone()))
            .collect();
        let ops: Vec<PatchOp> = if !fixes.is_empty() && r.pct(30) {
            fixes[r.below(fixes.len())].clone()
        } else {
            (0..1 + r.below(3)).filter_map(|_| edit(&r, &s)).collect()
        };
        if ops.is_empty() {
            continue;
        }
        let before = (s.canonical_files(), json_of(&s.diagnostics()));
        if r.pct(4) {
            repair(&mut s);
            history.push("repair".into());
        } else {
            let text = ops
                .iter()
                .map(PatchOp::to_json)
                .collect::<Vec<_>>()
                .join(",");
            match s.patch(&ops) {
                Ok(_) => {
                    history.push(text);
                }
                Err(e) => {
                    if e.contains("internal") {
                        return Err(format!("seed {seed} step {step}: {e} {text}"));
                    }
                    if before != (s.canonical_files(), json_of(&s.diagnostics())) {
                        return Err(format!(
                            "seed {seed} step {step}: refused but changed: {e} {text}"
                        ));
                    }
                }
            }
        }
        let now = s.canonical_files();
        let project = reload(&now);
        let kept = json_of(&s.diagnostics());
        let fresh = json_of(&check_project(&project));
        let tell = |what: String| {
            let mut m = format!("seed {seed} step {step}: {what}\nhistory (last):\n");
            for h in history.iter().rev().take(3) {
                m.push_str(&format!("  {h}\n"));
            }
            m.push_str("BEFORE\n");
            for (p, x) in &before.0 {
                m.push_str(&format!("--- {p}\n{x}"));
            }
            m
        };
        if kept != fresh {
            let a: Vec<_> = kept.iter().filter(|x| !fresh.contains(x)).collect();
            let b: Vec<_> = fresh.iter().filter(|x| !kept.contains(x)).collect();
            return Err(tell(format!(
                "DIAGNOSTICS\nonly kept {a:#?}\nonly fresh {b:#?}"
            )));
        }
        if !kept.is_empty() {
            bad_steps += 1;
            if bad_steps > 3 {
                s = open(&clean)?;
                history.push("reopened".into());
                bad_steps = 0;
            }
            continue;
        }
        bad_steps = 0;
        clean = now.clone();
        if check_main(&project).is_some() {
            continue;
        }
        let want = build::compile(
            Os::host(),
            &project.items,
            &signatures(&project.items),
            "main",
        )
        .and_then(|c| c.link(file_names(&project.files)));
        let got = s.build(out).map(|_| std::fs::read(out).expect("exe"));
        match (want, got) {
            (Ok(w), Ok(g)) => {
                if w != g {
                    return Err(tell("EXECUTABLES DIFFER".into()));
                }
            }
            (Err(_), Err(_)) => {}
            (Ok(_), Err(e)) => {
                let e = match e {
                    graft::serve::BuildError::Failed(e) => e,
                    graft::serve::BuildError::Diagnostics(d) => format!("{d:?}"),
                };
                return Err(tell(format!("ONLY FRESH BUILDS: {e}")));
            }
            (Err(e), Ok(_)) => return Err(tell(format!("ONLY SERVE BUILDS: {e}"))),
        }
    }
    Ok(())
}

/// A function that is added ends the error of the one that called it before it was there.
#[test]
fn a_function_that_is_added_ends_the_error_about_its_name() {
    let text = "fn main() {\n    print(twice(4));\n}\n";
    let Ok(mut s) = Session::from_sources(&[("main.gft", text)]) else {
        panic!("it does not parse");
    };
    assert_eq!(s.diagnostics().len(), 1, "{:?}", json_of(&s.diagnostics()));
    let twice = "fn twice(n: i64) -> i64 { n * 2 }".to_string();
    s.patch(&[op("insert", "", None, None, Some(twice))])
        .expect("it is added");
    assert_eq!(json_of(&s.diagnostics()), Vec::<String>::new());
}

#[test]
fn a_session_agrees_with_a_new_check_whatever_names_stand_for() {
    let cases = common::setting("GRAFT_SESSION_CASES", 40);
    let next = std::sync::atomic::AtomicU64::new(common::first_seed());
    let end = next.load(std::sync::atomic::Ordering::Relaxed) + cases;
    let dir = common::scratch_dir("session-names");
    let wrong = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for worker in 0..std::thread::available_parallelism().map_or(4, |n| n.get().min(12)) {
            let (next, dir, wrong) = (&next, &dir, &wrong);
            let work = move || loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= end {
                    break;
                }
                if let Err(e) = run(seed, &dir.join(format!("{worker}.exe"))) {
                    wrong.lock().expect("no panic").push(e);
                }
            };
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn_scoped(scope, work)
                .expect("spawn");
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
    let wrong = wrong.into_inner().expect("no panic");
    let shortest = wrong.iter().min_by_key(|e| e.len());
    assert!(
        wrong.is_empty(),
        "{} seeds:\n{}",
        wrong.len(),
        shortest.expect("one")
    );
}
