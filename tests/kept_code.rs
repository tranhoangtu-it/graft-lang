//! Edits whose effect lies in another function, followed by a build: what the session kept
//! must not outlive them. Each step compares with starting over.
use graft::build;
use graft::check::signatures;
use graft::link::Os;
use graft::parser::parse_in;
use graft::patch::PatchOp;
use graft::project::{file_names, module_of_path, Project, SourceFile};
use graft::serve::Session;

fn op(op: &str, at: &str, expect_hash: Option<String>, with: Option<&str>) -> PatchOp {
    PatchOp {
        op: op.to_string(),
        at: at.to_string(),
        expect_hash,
        expect_item: None,
        index: None,
        with: with.map(str::to_string),
    }
}

fn image_from_scratch(s: &Session) -> Vec<u8> {
    let (mut files, mut items) = (Vec::new(), Vec::new());
    for (k, (path, text)) in s.canonical_files().into_iter().enumerate() {
        let module = module_of_path(&path).expect("a module");
        items.extend(parse_in(&text, k as u32, &module).expect("parses").items);
        files.push(SourceFile::new(path, text));
    }
    let p = Project { files, items };
    let code =
        build::compile(Os::host(), &p.items, &signatures(&p.items), "main").expect("compiles");
    code.link(file_names(&p.files)).expect("links")
}

fn same_as_from_scratch(sources: &[(&str, &str)], at: &str, new: &str) {
    let mut s = Session::from_sources(sources).expect("parses");
    let dir = std::env::temp_dir().join(format!("graft-edits-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let build = |s: &mut Session, step: &str| {
        // A new file each time: the last one may still be held by a virus scanner.
        let out = dir.join(format!("{}-{step}.exe", at.replace(':', "_")));
        s.build(&out).map_err(|_| "build refused").expect("builds");
        assert!(
            std::fs::read(&out).expect("exe") == image_from_scratch(s),
            "{at}: {step}"
        );
    };
    build(&mut s, "before");
    let expect_hash = Some(s.tree(at).expect("the item")[0].hash.clone());
    s.patch(&[op("replace", at, expect_hash, Some(new))])
        .expect("applies");
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    build(&mut s, "after");
}

const DOUBLED: &str = "fn f(x: f64) -> i64 {\n    return to_i64(x * 2.0);\n}\n";

#[test]
fn a_parameter_of_another_type_reaches_every_caller() {
    let f = "fn f(x: i64) -> i64 {\n    return 7;\n}\n\n";
    // In the same file, inside of the same module, and in a generic function.
    same_as_from_scratch(
        &[(
            "main.gft",
            &format!("{f}fn main() uses io {{\n    print(f(3));\n}}\n"),
        )],
        "f",
        DOUBLED,
    );
    let other = format!("{f}fn g() -> i64 {{\n    return f(3);\n}}\n");
    same_as_from_scratch(
        &[
            (
                "main.gft",
                "fn main() uses io {\n    print(other::g());\n}\n",
            ),
            ("other.gft", &other),
        ],
        "other::f",
        DOUBLED,
    );
    let generic = format!("{f}fn wrap<T>(x: T) -> i64 {{\n    return f(3);\n}}\n\nfn main() uses io {{\n    print(wrap(\"a\"));\n}}\n");
    same_as_from_scratch(&[("main.gft", &generic)], "f", DOUBLED);
}

#[test]
fn a_generic_function_and_a_constant_reach_their_users() {
    let src = "const K: i64 = 1;\n\nfn twice<T>(x: T) -> vec<T> {\n    return [clone(x), x];\n}\n\nfn main() uses io {\n    print(twice(K));\n}\n";
    same_as_from_scratch(
        &[("main.gft", src)],
        "twice",
        "fn twice<T>(x: T) -> vec<T> {\n    return [clone(x), clone(x), x];\n}\n",
    );
    same_as_from_scratch(&[("main.gft", src)], "K", "const K: i64 = 2;\n");
}

#[test]
fn a_function_given_as_a_value_is_checked_when_it_changes() {
    let src = "fn less(a: &i64, b: &i64) -> bool {\n    return a < b;\n}\n\nfn main() uses io {\n    let mut v = [2, 1];\n    sort_by(&mut v, less);\n    print(v);\n}\n";
    let mut s = Session::from_sources(&[("main.gft", src)]).expect("parses");
    let expect_hash = Some(s.tree("less").expect("it")[0].hash.clone());
    let with = Some("fn less(a: &i64, b: &i64) -> f64 {\n    return 0.5;\n}\n");
    s.patch(&[op("replace", "less", expect_hash, with)])
        .expect("applies");
    assert_eq!(s.diagnostics().len(), 1);
}

#[test]
fn stale_inserts_and_deletes_are_refused() {
    let mut s = Session::from_sources(&[("main.gft", "fn main() uses io {\n    print(1);\n}\n")])
        .expect("parses");
    for (what, at) in [
        ("insert", "main/body"),
        ("delete", "main/body/0"),
        ("delete", "main"),
    ] {
        let with = (what == "insert").then_some("print(2);");
        let stale = op(what, at, Some("0000000000000000".to_string()), with);
        let said = s.patch(&[stale]).map(|_| ()).expect_err("it is stale");
        assert!(said.contains("E0902"), "{what} {at}: {said}");
    }
}

#[cfg(windows)]
#[test]
fn an_error_names_the_file_it_happens_in() {
    let mut s = Session::from_sources(&[("a.gft", "fn one() -> i64 {\n    let v = [1];\n    let i = 3;\n    return v[i];\n}\n"), ("main.gft", "fn main() uses io {\n    let v = [1, 2];\n    let i = 7;\n    if i > 8 {\n        print(a::one());\n    }\n    print(v[i]);\n}\n")]).expect("parses");
    let out = std::env::temp_dir().join(format!("graft-file-{}.exe", std::process::id()));
    s.build(&out).map_err(|_| "build refused").expect("builds");
    let ran = std::process::Command::new(&out).output().expect("runs");
    let _ = std::fs::remove_file(&out);
    assert!(
        String::from_utf8_lossy(&ran.stderr).contains("at main.gft:5 in main"),
        "{ran:?}"
    );
}

#[cfg(windows)]
#[test]
fn an_error_in_a_long_expression_names_the_line_of_its_operator() {
    let name = "quite_a_long_name_for_a_number";
    for (tag, sum, at) in [
        // An operand that is worked out on a line of its own.
        (
            "part",
            "N / 3 + N / 5 + N / 7 / zero + N / 9 + N / 11",
            "/ zero",
        ),
        // One long chain starts where its first operand stands.
        ("chain", "N * N / zero * N * N * N", "_number\n"),
    ] {
        let sum = sum.replace('N', name);
        let src = format!(
            "fn main() uses io {{\n    let {name} = 7;\n    let zero = 0;\n    print({sum});\n}}\n"
        );
        let mut s = Session::from_sources(&[("main.gft", &src)]).expect("parses");
        let text = s.canonical_files()[0].1.clone();
        let line = 1 + text[..text.find(at).expect("the place")]
            .matches('\n')
            .count();
        assert!(line > 4 && text.lines().count() > 9, "too short: {text}");
        let out = std::env::temp_dir().join(format!("graft-{tag}-{}.exe", std::process::id()));
        s.build(&out).map_err(|_| "build refused").expect("builds");
        let ran = std::process::Command::new(&out).output().expect("runs");
        let _ = std::fs::remove_file(&out);
        let said = String::from_utf8_lossy(&ran.stderr).into_owned();
        assert!(
            said.contains(&format!("at main.gft:{line} in main")),
            "{said}{text}"
        );
    }
}
