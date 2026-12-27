//! Struct declarations, literals and field paths: what the checker accepts, the
//! stable code of every rejection, and that each machine fix really repairs the
//! program.

mod common;

use common::{diag_codes, project_from};
use graft::check;
use graft::parser;
use graft::patch::{self, PatchOp};
use graft::printer;
use graft::serve::Session;

const POINTS: &str = "struct Pt { x: i64, y: i64 }\n";

fn with_points(rest: &str) -> String {
    format!("{POINTS}{rest}")
}

fn codes(src: &str) -> Vec<String> {
    diag_codes(src)
}

/// Applies the first diagnostic fix that exists and returns the new source.
fn fixed(src: &str) -> String {
    let parsed = parser::parse_file(src, 0).expect("parses");
    let proj = project_from(src).expect("parses");
    let diags = check::check_project(&proj);
    let fix = diags
        .iter()
        .find_map(|d| d.fix.as_ref())
        .unwrap_or_else(|| panic!("a diagnostic with a fix in {diags:?}"));
    let items = patch::apply_all(&parsed.items, &fix.patch).expect("fix applies");
    printer::print_file(&items, &parsed.end_comments)
}

#[test]
fn a_well_formed_struct_program_has_no_errors() {
    let src = "struct Pt { x: i64, y: i64 }\n\
        struct Seg { a: Pt, b: Pt, on: bool, name: text }\n\
        fn mk(x: i64, y: i64) -> Pt { return Pt { x: x, y: y }; }\n\
        fn flip(s: Seg) -> Seg {\n\
            let mut t = s;\n\
            t.on = !s.on;\n\
            t.a.x = s.b.y;\n\
            return t;\n\
        }\n\
        fn len2(p: Pt) -> i64 { return p.x * p.x + p.y * p.y; }\n\
        fn main() uses io {\n\
            let p = mk(3, 4);\n\
            let mut s = Seg { a: p, b: Pt { x: 1, y: 2 }, on: true, name: \"seg\" };\n\
            s = flip(s);\n\
            s.b = p;\n\
            mk(5, 6);\n\
            print(len2(s.a) + s.b.y);\n\
            print_text(s.name);\n\
        }\n";
    assert_eq!(codes(src), Vec::<String>::new());
}

#[test]
fn declaration_errors_have_stable_codes() {
    assert_eq!(codes("struct A { x: i64, x: bool }"), ["E0501"]);
    assert_eq!(codes("struct A { a: [i64; 2] }"), ["E0502"]);
    assert_eq!(codes("struct A { r: &[i64] }"), ["E0502"]);
    assert_eq!(codes("struct A { a: A }"), ["E0503"]);
    assert_eq!(
        codes("struct A { b: B }\nstruct B { a: A }"),
        ["E0503", "E0503"]
    );
    assert_eq!(codes("struct A { b: Missing }"), ["E0504"]);
    assert_eq!(codes("struct A {}"), ["E0506"]);
    assert_eq!(codes("struct A { x: i64 }\nfn A() {}"), ["E0103"]);
    assert_eq!(codes("struct A { x: i64 }\nstruct A { y: i64 }"), ["E0103"]);
    assert_eq!(codes("struct i64 { x: i64 }"), ["E0103"]);
    assert_eq!(codes("struct print { x: i64 }"), ["E0103"]);
}

#[test]
fn a_struct_may_not_outgrow_the_scalar_limit() {
    let fields = |prefix: &str, n: usize| {
        (0..n)
            .map(|i| format!("{prefix}{i}: i64"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let sixty_four = format!("struct A {{ {} }}", fields("f", 64));
    assert_eq!(codes(&sixty_four), Vec::<String>::new());
    let sixty_five = format!("struct A {{ {} }}", fields("f", 65));
    assert_eq!(codes(&sixty_five), ["E0505"]);
    let nested = format!(
        "struct A {{ {} }}\nstruct B {{ x: A, y: A }}",
        fields("f", 40)
    );
    assert_eq!(codes(&nested), ["E0505"]);
}

#[test]
fn unknown_types_are_reported_wherever_a_type_is_written() {
    assert_eq!(codes("fn f(p: Missing) {}"), ["E0504"]);
    assert_eq!(codes("fn f() -> Missing { }"), ["E0504", "E0205"]);
    assert_eq!(codes("fn main() { let a: Missing = 1; }"), ["E0504"]);
    assert_eq!(
        codes("fn main() { let a = Nope { x: 1 }; }"),
        ["E0504"],
        "an unknown struct in a literal"
    );
}

#[test]
fn literal_errors_have_stable_codes() {
    let lit = |body: &str| with_points(&format!("fn main() {{ let p = {body}; }}"));
    assert_eq!(codes(&lit("Pt { x: 1 }")), ["E0510"]);
    assert_eq!(codes(&lit("Pt { x: 1, x: 2, y: 3 }")), ["E0510"]);
    assert_eq!(codes(&lit("Pt { y: 2, x: 1 }")), ["E0511"]);
    assert_eq!(codes(&lit("Pt { x: 1, z: 2, y: 3 }")), ["E0512"]);
    assert_eq!(codes(&lit("Pt { x: true, y: 1 }")), ["E0201"]);
}

#[test]
fn field_path_errors_have_stable_codes() {
    let body = |stmts: &str| with_points(&format!("fn main() uses io {{ {stmts} }}"));
    assert_eq!(
        codes(&body("let p = Pt { x: 1, y: 2 }; print(p.z);")),
        ["E0512"]
    );
    assert_eq!(codes(&body("let a = 1; print(a.x);")), ["E0513"]);
    assert_eq!(
        codes(&body("let p = Pt { x: 1, y: 2 }; print(p.x.y);")),
        ["E0513"]
    );
    assert_eq!(codes(&body("print(q.x);")), ["E0101"]);
    assert_eq!(
        codes(&body("let p = Pt { x: 1, y: 2 }; if p == p { print(1); }")),
        ["E0201"]
    );
    assert_eq!(
        codes(&body("let p = Pt { x: 1, y: 2 }; print(p);")),
        ["E0201"]
    );
    assert_eq!(
        codes(&body("let p = Pt { x: 1, y: 2 }; let q: i64 = p;")),
        ["E0201"]
    );
}

#[test]
fn only_variables_declared_mutable_have_assignable_fields() {
    let src = with_points("fn main() { let p = Pt { x: 1, y: 2 }; p.x = 3; }");
    assert_eq!(codes(&src), ["E0203"]);
    let repaired = fixed(&src);
    assert!(repaired.contains("let mut p = Pt"), "{repaired}");
    assert!(codes(&repaired).is_empty(), "{repaired}");
    assert_eq!(
        codes(&with_points("fn f(p: Pt) { p.x = 1; }")),
        ["E0203"],
        "parameters are never assignable"
    );
    assert_eq!(
        codes(&with_points(
            "fn main() { let mut p = Pt { x: 1, y: 2 }; p.x = true; }"
        )),
        ["E0201"]
    );
}

#[test]
fn a_struct_returning_call_must_be_bound_before_it_is_used() {
    let defs = with_points(
        "fn mk() -> Pt { return Pt { x: 1, y: 2 }; }\nfn len2(p: Pt) -> i64 { return p.x; }\n",
    );
    let ok = |body: &str| codes(&format!("{defs}fn f() -> Pt {{ {body} }}"));
    assert!(ok("return mk();").is_empty());
    assert!(ok("let p = mk(); return p;").is_empty());
    assert!(ok("let mut p = mk(); p = mk(); mk(); return p;").is_empty());
    assert_eq!(ok("let n = len2(mk()); return mk();"), ["E0514"]);
    assert_eq!(
        codes(&format!(
            "{defs}struct Pair {{ a: Pt, b: Pt }}\nfn g() -> Pair {{ return Pair {{ a: mk(), b: mk() }}; }}"
        )),
        ["E0514", "E0514"]
    );
}

#[test]
fn a_field_cannot_be_borrowed() {
    let src = with_points("fn f(a: &[i64]) {}\nfn main() { let p = Pt { x: 1, y: 2 }; f(&p.x); }");
    assert_eq!(codes(&src), ["E0515"]);
}

#[test]
fn typo_fixes_repair_variable_field_and_literal_names() {
    let var = with_points(
        "fn main() uses io {\n    let point = Pt { x: 1, y: 2 };\n    print(pont.x);\n}\n",
    );
    let repaired = fixed(&var);
    assert!(repaired.contains("print(point.x)"), "{repaired}");
    assert!(codes(&repaired).is_empty(), "{repaired}");

    let field =
        with_points("fn main() uses io {\n    let p = Pt { x: 1, y: 2 };\n    print(p.xx);\n}\n");
    let repaired = fixed(&field);
    assert!(repaired.contains("print(p.x)"), "{repaired}");
    assert!(codes(&repaired).is_empty(), "{repaired}");

    let assign = with_points("fn main() {\n    let mut p = Pt { x: 1, y: 2 };\n    p.yy = 3;\n}\n");
    let repaired = fixed(&assign);
    assert!(repaired.contains("p.y = 3;"), "{repaired}");
    assert!(codes(&repaired).is_empty(), "{repaired}");

    let literal = with_points("fn main() {\n    let p = Pt { x: 1, yy: 2 };\n}\n");
    let repaired = fixed(&literal);
    assert!(repaired.contains("Pt { x: 1, y: 2 }"), "{repaired}");
    assert!(codes(&repaired).is_empty(), "{repaired}");

    let name = with_points("fn main() {\n    let p = Ptt { x: 1, y: 2 };\n}\n");
    let repaired = fixed(&name);
    assert!(repaired.contains("Pt { x: 1, y: 2 }"), "{repaired}");
    assert!(codes(&repaired).is_empty(), "{repaired}");

    let ty = with_points("fn f(p: Ptt) {}\n");
    let repaired = fixed(&ty);
    assert!(repaired.contains("fn f(p: Pt)"), "{repaired}");
    assert!(codes(&repaired).is_empty(), "{repaired}");
}

#[test]
fn field_order_fix_applies_only_when_it_cannot_change_behavior() {
    let src = with_points("fn main() {\n    let p = Pt { y: 2, x: 1 };\n}\n");
    let repaired = fixed(&src);
    assert!(repaired.contains("Pt { x: 1, y: 2 }"), "{repaired}");
    assert!(codes(&repaired).is_empty(), "{repaired}");

    let with_call = with_points(
        "fn next() -> i64 { return 1; }\nfn main() {\n    let p = Pt { y: next(), x: 1 };\n}\n",
    );
    let proj = project_from(&with_call).expect("parses");
    let diags = check::check_project(&proj);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].code, "E0511");
    assert!(diags[0].fix.is_none(), "a reorder could change call order");
}

#[test]
fn changing_a_struct_changes_its_signature_hash() {
    let hash = |src: &str| {
        let parsed = parser::parse_file(src, 0).expect("parses");
        check::signature_hash(&parsed.items[0])
    };
    let base = hash("struct Pt { x: i64, y: i64 }");
    assert_eq!(base, hash("// note\nstruct Pt {\n  x : i64 , y: i64 }"));
    assert_ne!(base, hash("struct Pt { x: i64, y: bool }"));
    assert_ne!(base, hash("struct Pt { x: i64, y: i64, z: i64 }"));
    assert_ne!(base, hash("struct Pt { y: i64, x: i64 }"));
    assert_ne!(base, hash("fn Pt(x: i64, y: i64) {}"));
}

fn expect_output(src: &str, want: &str) {
    let (out, code) = common::run(src);
    assert_eq!(code, 0, "exit code\n{src}");
    assert_eq!(out, want, "output\n{src}");
}

#[test]
fn structs_nest_copy_and_pass_by_value() {
    let src = "struct Pt { x: i64, y: i64 }\n\
        struct Seg { a: Pt, b: Pt, on: bool }\n\
        fn mk(x: i64, y: i64) -> Pt { return Pt { x: x, y: y }; }\n\
        fn swap(p: Pt) -> Pt { return Pt { x: p.y, y: p.x }; }\n\
        fn len2(p: Pt) -> i64 { return p.x * p.x + p.y * p.y; }\n\
        fn span(s: Seg) -> i64 {\n\
            if s.on { return len2(s.b) - len2(s.a); }\n\
            return 0;\n\
        }\n\
        fn flip(s: Seg) -> Seg {\n\
            let mut t = s;\n\
            t.on = !s.on;\n\
            t.a = s.b;\n\
            t.b = s.a;\n\
            return t;\n\
        }\n\
        fn main() uses io {\n\
            let mut p = mk(3, 4);\n\
            print(p.x);\n\
            print(p.y);\n\
            p = Pt { x: p.y, y: p.x };\n\
            print(p.x);\n\
            print(p.y);\n\
            let q = swap(p);\n\
            print(q.x * 10 + q.y);\n\
            let mut s = Seg { a: p, b: Pt { x: 1, y: 2 }, on: true };\n\
            print(span(s));\n\
            s = flip(s);\n\
            print(s.a.x);\n\
            print(s.b.x);\n\
            print(span(s));\n\
            if s.on { print(1); } else { print(0); }\n\
            s.b = mk(7, 8);\n\
            print(s.b.y);\n\
            p.x = len2(s.b);\n\
            print(p.x);\n\
        }\n";
    expect_output(src, "3\n4\n4\n3\n34\n-20\n1\n4\n0\n0\n8\n113\n");
}

#[test]
fn struct_fields_and_arguments_are_evaluated_in_written_order() {
    let src = "struct Pt { x: i64, y: i64 }\n\
        struct Seg { a: Pt, b: Pt, on: bool }\n\
        fn tick(n: i64) -> i64 uses io { print(n); return n; }\n\
        fn len2(p: Pt) -> i64 { return p.x * p.x + p.y * p.y; }\n\
        fn main() uses io {\n\
            let t = Pt { x: tick(1), y: tick(2) };\n\
            let u = Seg { a: Pt { x: tick(3), y: tick(4) }, b: Pt { x: tick(5), y: tick(6) }, on: tick(7) > 0 };\n\
            let n = len2(Pt { x: tick(8), y: tick(9) });\n\
            print(100 + t.x + u.b.y + n);\n\
        }\n";
    expect_output(src, "1\n2\n3\n4\n5\n6\n7\n8\n9\n252\n");
}

#[test]
fn text_and_bool_fields_travel_through_results_and_parameters() {
    let src = "struct Tag { name: text, on: bool, id: i64 }\n\
        fn tag(id: i64) -> Tag { return Tag { name: \"tag\", on: id > 1, id: id }; }\n\
        fn show(t: Tag) uses io {\n\
            print_text(t.name);\n\
            if t.on { print(t.id); } else { print(0 - t.id); }\n\
        }\n\
        fn main() uses io {\n\
            let a = tag(5);\n\
            let b = tag(1);\n\
            show(a);\n\
            show(b);\n\
            print(len(a.name));\n\
            print(byte_at(b.name, 1));\n\
        }\n";
    expect_output(src, "tag5\ntag-1\n3\n97\n");
}

#[test]
fn assigning_a_struct_that_reads_itself_is_exact() {
    let src = "struct Pt { x: i64, y: i64 }\n\
        struct Seg { a: Pt, b: Pt }\n\
        fn main() uses io {\n\
            let mut p = Pt { x: 1, y: 2 };\n\
            p = Pt { x: p.y, y: p.x };\n\
            print(p.x);\n\
            print(p.y);\n\
            let p = Pt { x: p.y + 10, y: p.x + 20 };\n\
            print(p.x);\n\
            print(p.y);\n\
            let mut s = Seg { a: Pt { x: 1, y: 2 }, b: Pt { x: 3, y: 4 } };\n\
            s = Seg { a: s.b, b: s.a };\n\
            print(s.a.x);\n\
            print(s.b.y);\n\
            s.a = s.b;\n\
            print(s.a.y);\n\
            s.b = Pt { x: s.a.y, y: s.a.x };\n\
            print(s.b.x);\n\
            print(s.b.y);\n\
            if true {\n\
                let p = Pt { x: 100, y: 200 };\n\
                print(p.x);\n\
            }\n\
            print(p.x);\n\
        }\n";
    expect_output(src, "2\n1\n11\n22\n3\n2\n2\n2\n1\n100\n11\n");
}

#[test]
fn struct_results_work_in_loops_and_recursion() {
    let src = "struct Pair { a: i64, b: i64 }\n\
        fn step(p: Pair) -> Pair { return Pair { a: p.b, b: p.a + p.b }; }\n\
        fn fib(n: i64) -> i64 {\n\
            let mut p = Pair { a: 0, b: 1 };\n\
            let mut i = 0;\n\
            while i < n { p = step(p); i = i + 1; }\n\
            return p.a;\n\
        }\n\
        fn twice(p: Pair) -> Pair {\n\
            let q = step(p);\n\
            return step(q);\n\
        }\n\
        fn rec(n: i64) -> Pair {\n\
            if n == 0 { return Pair { a: 0, b: 1 }; }\n\
            let p = rec(n - 1);\n\
            return step(p);\n\
        }\n\
        fn main() uses io {\n\
            print(fib(10));\n\
            print(fib(50));\n\
            let t = twice(Pair { a: 0, b: 1 });\n\
            print(t.a);\n\
            print(t.b);\n\
            let r = rec(10);\n\
            print(r.a);\n\
            step(r);\n\
        }\n";
    expect_output(src, "55\n12586269025\n1\n2\n55\n");
}

/// A struct of 64 `i64` fields (the most one may have), a function returning it
/// and a `main` that calls it `calls` times, dropping each result.
fn wide_results(calls: usize) -> String {
    let fields: Vec<String> = (0..64).map(|i| format!("f{i}: i64")).collect();
    let values: Vec<String> = (0..64).map(|i| format!("f{i}: x")).collect();
    format!(
        "struct Wide {{ {} }}\n\
         fn wide(x: i64) -> Wide {{ return Wide {{ {} }}; }}\n\
         fn main() uses io {{\n{}    print(7);\n}}\n",
        fields.join(", "),
        values.join(", "),
        "    wide(0);\n".repeat(calls)
    )
}

#[test]
fn struct_results_count_toward_the_frame_limit() {
    // 1024 results of 64 scalars fill the 65,536-element limit exactly.
    assert!(codes(&wide_results(1024)).is_empty());
    assert_eq!(codes(&wide_results(1025)), ["E0409"]);
}

#[test]
fn a_frame_full_of_struct_results_still_runs() {
    expect_output(&wide_results(1024), "7\n");
}

#[test]
fn lowering_refuses_more_temporaries_than_the_limit_even_unchecked() {
    let build = |calls: usize| {
        let proj = project_from(&wide_results(calls)).expect("parses");
        let sigs = check::signatures(&proj.items);
        let main = proj.items.iter().find(|f| f.val == "main").expect("main");
        graft::lower::compile_item(main, &sigs)
    };
    assert!(build(1024).is_ok());
    assert!(build(1025).is_err());
}

#[test]
fn a_struct_shadowed_by_a_scalar_in_a_block_is_the_struct_again_after_it() {
    let src = "struct Pt { x: i64, y: i64 }\n\
        fn main() uses io {\n\
            let p = Pt { x: 1, y: 2 };\n\
            if true {\n\
                let p = 5;\n\
                print(p);\n\
            }\n\
            let q = p;\n\
            print(q.x + q.y * 10);\n\
        }\n";
    expect_output(src, "5\n21\n");
}

#[test]
fn a_result_type_swapped_under_an_unchanged_caller_is_compiled_again() {
    let source = "struct Pt {\n    x: i64,\n    y: i64,\n}\n\n\
        struct Wide {\n    x: i64,\n    y: i64,\n    z: i64,\n}\n\n\
        fn make() -> Pt {\n    return Pt { x: 1, y: 2 };\n}\n\n\
        fn main() uses io {\n    let p = make();\n    print(p.x);\n}\n";
    let mut s = Session::from_sources(&[("a.gft", source)]).expect("parses");
    assert!(s.diagnostics().is_empty());
    let out = std::env::temp_dir().join(format!("graft-wide-{}.exe", std::process::id()));
    s.build(&out).map_err(|_| "build refused").expect("builds");
    let hash = s.tree("make").expect("make")[0].hash.clone();
    let new_make = "fn make() -> Wide {\n    return Wide { x: 1, y: 2, z: 3 };\n}\n";
    let replace = PatchOp {
        op: "replace".to_string(),
        at: "make".to_string(),
        expect_hash: Some(hash),
        index: None,
        with: Some(new_make.to_string()),
    };
    s.patch(&[replace]).expect("patch applies");
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    s.build(&out).map_err(|_| "build refused").expect("builds");
    let run = std::process::Command::new(&out).output().expect("run exe");
    assert_eq!(
        String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n"),
        "1\n"
    );
    assert_eq!(run.status.code(), Some(0));
    let _ = std::fs::remove_file(&out);
}
