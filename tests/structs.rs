//! Struct declarations, literals and field paths: what the checker accepts, the
//! stable code of every rejection, and that each machine fix really repairs the
//! program.

mod common;

use common::{diag_codes, project_from};
use graft::check;
use graft::parser;
use graft::patch;
use graft::printer;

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
