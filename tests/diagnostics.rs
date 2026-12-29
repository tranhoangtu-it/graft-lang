//! Every diagnostic code fires on a minimal program, and every machine-applicable
//! fix actually makes the program compile.

mod common;

use common::{compile, diag_codes, project_from};
use graft::ast::{locate, node_at};
use graft::check;
use graft::hash::to_hex;
use graft::parser;
use graft::patch::{self, PatchOp};
use graft::printer;

fn codes(src: &str) -> Vec<String> {
    diag_codes(src)
}

#[test]
fn syntax_errors_have_stable_codes() {
    assert_eq!(codes("fn main() { @ }"), ["E0001"]);
    assert_eq!(codes("fn main( {"), ["E0002"]);
    assert_eq!(
        codes("fn main() { let a: i64 = 9223372036854775809; }"),
        ["E0003"]
    );
    assert_eq!(codes("fn main() { let a: [i64; n] = [1, 2]; }"), ["E0002"]);
}

#[test]
fn semantic_errors_have_stable_codes() {
    assert_eq!(codes("fn main() uses io { print(zz); }"), ["E0101"]);
    assert_eq!(codes("fn main() { nope(1); }"), ["E0102"]);
    assert_eq!(codes("fn f() {}\nfn f() {}"), ["E0103"]);
    assert_eq!(codes("fn print() {}"), ["E0103"]);
    assert_eq!(codes("fn main() { let a: float = 1; }"), ["E0504"]);
    assert_eq!(codes("fn main() { let a: bool = 1; }"), ["E0201"]);
    assert_eq!(codes("fn f(a: i64) {}\nfn main() { f(1, 2); }"), ["E0202"]);
    assert_eq!(codes("fn main() { let x: i64 = 1; x = 2; }"), ["E0203"]);
    assert_eq!(codes("fn f() { return 1; }"), ["E0204"]);
    assert_eq!(codes("fn f() -> i64 { return; }"), ["E0204"]);
    assert_eq!(codes("fn f() -> i64 { }"), ["E0205"]);
    assert_eq!(
        codes("fn f(c: bool) -> i64 { if c { return 1; } }"),
        ["E0205"]
    );
    assert_eq!(codes("fn main() uses io { let x = print(1); }"), ["E0207"]);
    assert_eq!(codes("fn f() { print(1); }"), ["E0301"]);
    // Everybody knows that a program prints.
    assert!(codes("fn main() { print(1); }").is_empty());
    assert_eq!(codes("fn main() uses net { }"), ["E0302"]);
}

#[test]
fn missing_main_is_reported_only_when_building() {
    let proj = project_from("fn f() {}\n").expect("parses");
    assert!(check::check_project(&proj).is_empty());
    assert_eq!(
        check::check_main(&proj).map(|d| d.code),
        Some("E0206".to_string())
    );
    let proj = project_from("fn main(x: i64) {}\n").expect("parses");
    assert_eq!(
        check::check_main(&proj).map(|d| d.code),
        Some("E0206".to_string())
    );
}

#[test]
fn well_typed_programs_have_no_errors() {
    let src = "fn f(a: i64, b: bool) -> i64 {\n    if b { return a; } else { return -a; }\n}\n\
               fn main() uses io {\n    let mut x: i64 = f(1, true) * 2 + 3 % 2;\n    while x > 0 && !(x == 5) { x = x - 1; }\n    print(x);\n}\n";
    assert!(codes(src).is_empty(), "{:?}", codes(src));
}

#[test]
fn effect_must_be_declared_transitively() {
    let src = "fn log(x: i64) uses io { print(x); }\nfn f() { log(1); }\n";
    assert_eq!(codes(src), ["E0301"]);
}

/// Applies the first diagnostic's fix and returns the new source text.
fn apply_first_fix(src: &str) -> String {
    let parsed = parser::parse_file(src, 0).expect("parses");
    let proj = project_from(src).expect("parses");
    let diags = check::check_project(&proj);
    let fix = diags
        .iter()
        .find_map(|d| d.fix.as_ref())
        .expect("a diagnostic with a fix");
    let items = patch::apply_all(&parsed.items, &fix.patch).expect("fix applies");
    printer::print_file(&items, &parsed.end_comments)
}

#[test]
fn effect_fix_makes_the_program_compile() {
    let fixed = apply_first_fix("fn f() { print(1); }\nfn main() { f(); }\n");
    assert!(fixed.contains("fn f() uses io {"), "{fixed}");
    assert!(compile(&fixed).is_ok());
}

#[test]
fn mutability_fix_makes_the_program_compile() {
    let fixed =
        apply_first_fix("fn main() uses io {\n    let x: i64 = 1;\n    x = 2;\n    print(x);\n}\n");
    assert!(fixed.contains("let mut x: i64 = 1;"), "{fixed}");
    assert!(compile(&fixed).is_ok());
}

#[test]
fn typo_fixes_make_the_program_compile() {
    let var =
        apply_first_fix("fn main() uses io {\n    let total: i64 = 5;\n    print(totl);\n}\n");
    assert!(var.contains("print(total)"), "{var}");
    assert!(compile(&var).is_ok());
    let func = apply_first_fix("fn main() uses io {\n    prnt(1);\n}\n");
    assert!(func.contains("print(1)"), "{func}");
    assert!(compile(&func).is_ok());
}

fn hash_at(src: &str, path: &str) -> String {
    let parsed = parser::parse_file(src, 0).expect("parses");
    let idx = locate(&parsed.items, path).expect("path exists");
    to_hex(node_at(&parsed.items, &idx).hash())
}

fn apply_ops(src: &str, ops: &[PatchOp]) -> Result<String, String> {
    let parsed = parser::parse_file(src, 0).expect("parses");
    let items = patch::apply_all(&parsed.items, ops)?;
    Ok(printer::print_file(&items, &parsed.end_comments))
}

fn op(
    kind: &str,
    at: &str,
    hash: Option<String>,
    index: Option<usize>,
    with: Option<&str>,
) -> PatchOp {
    PatchOp {
        op: kind.into(),
        at: at.into(),
        expect_hash: hash,
        expect_item: None,
        index,
        with: with.map(String::from),
    }
}

const MAIN_ONE: &str = "// keep me\nfn main() {\n    // first\n    print(1);\n}\n";

#[test]
fn replace_edits_one_node_and_keeps_comments() {
    let at = "main/body/0/expr/0";
    let ops = [op(
        "replace",
        at,
        Some(hash_at(MAIN_ONE, at)),
        None,
        Some("41 + 1"),
    )];
    let out = apply_ops(MAIN_ONE, &ops).expect("applies");
    assert_eq!(
        out,
        "// keep me\nfn main() {\n    // first\n    print(41 + 1);\n}\n"
    );
}

#[test]
fn insert_and_delete_statements() {
    let body = "main/body";
    let ops = [op(
        "insert",
        body,
        Some(hash_at(MAIN_ONE, body)),
        Some(0),
        Some("print(0);"),
    )];
    let out = apply_ops(MAIN_ONE, &ops).expect("applies");
    assert!(
        out.contains("    print(0);\n    // first\n    print(1);"),
        "{out}"
    );

    let stmt = "main/body/0";
    let ops = [op(
        "delete",
        stmt,
        Some(hash_at(MAIN_ONE, stmt)),
        None,
        None,
    )];
    let out = apply_ops(MAIN_ONE, &ops).expect("applies");
    assert_eq!(out, "// keep me\nfn main() {}\n");

    let ops = [op("insert", "", None, Some(1), Some("fn helper() {}"))];
    let out = apply_ops(MAIN_ONE, &ops).expect("applies");
    assert!(out.ends_with("}\n\nfn helper() {}\n"), "{out}");
}

#[test]
fn stale_or_unhashed_patches_are_rejected() {
    let at = "main/body/0/expr/0";
    let stale = [op(
        "replace",
        at,
        Some("0000000000000000".into()),
        None,
        Some("2"),
    )];
    let err = apply_ops(MAIN_ONE, &stale).expect_err("stale");
    assert!(
        err.contains("E0902") && err.contains(&hash_at(MAIN_ONE, at)),
        "{err}"
    );

    let missing = [op("replace", at, None, None, Some("2"))];
    assert!(apply_ops(MAIN_ONE, &missing)
        .expect_err("no hash")
        .contains("E0901"));

    let bad_path = [op("delete", "main/nope", Some("0".into()), None, None)];
    assert!(apply_ops(MAIN_ONE, &bad_path)
        .expect_err("bad path")
        .contains("no child"));

    let bad_snippet = [op(
        "replace",
        at,
        Some(hash_at(MAIN_ONE, at)),
        None,
        Some("1 +"),
    )];
    assert!(apply_ops(MAIN_ONE, &bad_snippet)
        .expect_err("bad snippet")
        .contains("E0905"));
}

#[test]
fn patch_json_round_trips_through_a_diagnostic() {
    let proj = project_from("fn f() { print(1); }\n").expect("parses");
    let diag = &check::check_project(&proj)[0];
    let ops = patch::parse_patch(&diag.to_json()).expect("a diagnostic is a patch");
    assert_eq!(ops, diag.fix.as_ref().expect("fix").patch);
    let report = graft::diag::report_json(std::slice::from_ref(diag));
    assert_eq!(
        patch::parse_patch(&report).expect("a report is a patch"),
        ops
    );
}

#[test]
fn absurdly_deep_or_long_expressions_are_diagnosed_not_crashed() {
    common::on_big_stack(|| {
        let chain = format!(
            "fn main() {{ let a: i64 = {}; }}",
            vec!["1"; 100_000].join(" + ")
        );
        assert_eq!(codes(&chain), ["E0006"]);
        let parens = format!(
            "fn main() {{ let a: i64 = {}1{}; }}",
            "(".repeat(2000),
            ")".repeat(2000)
        );
        assert_eq!(codes(&parens), ["E0006"]);
        let unary = format!("fn main() {{ let a: i64 = {}1; }}", "-".repeat(5000));
        assert_eq!(codes(&unary), ["E0006"]);
        let blocks = format!(
            "fn main() {{ {}{} }}",
            "if true { ".repeat(300),
            "}".repeat(300)
        );
        assert_eq!(codes(&blocks), ["E0006"]);
    });
}

#[test]
fn realistic_nesting_is_accepted() {
    let nested = format!(
        "fn main() {{ {}{} }}",
        "if true { ".repeat(40),
        "}".repeat(40)
    );
    assert!(codes(&nested).is_empty());
}

#[test]
fn else_slot_only_accepts_a_block_or_an_if() {
    // `else` holding a block: a non-block snippet cannot even parse as a block.
    let src = "fn f(c: bool) {\n    if c {\n    } else {\n    }\n}\n";
    let at = "f/body/0/else";
    let bad = [op(
        "replace",
        at,
        Some(hash_at(src, at)),
        None,
        Some("let x: i64 = 1;"),
    )];
    assert!(apply_ops(src, &bad)
        .expect_err("not a block")
        .contains("E0905"));
    let ok = [op(
        "replace",
        at,
        Some(hash_at(src, at)),
        None,
        Some("{ return; }"),
    )];
    assert!(apply_ops(src, &ok)
        .expect("block is fine")
        .contains("if c {} else { return; }"));

    // `else` holding an `if` (an else-if chain): any other statement would corrupt the tree.
    let chain = "fn f(c: bool) {\n    if c {\n    } else if c {\n    }\n}\n";
    let bad = [op(
        "replace",
        at,
        Some(hash_at(chain, at)),
        None,
        Some("let x: i64 = 1;"),
    )];
    assert!(apply_ops(chain, &bad)
        .expect_err("not an if")
        .contains("E0909"));
    let ok = [op(
        "replace",
        at,
        Some(hash_at(chain, at)),
        None,
        Some("if c { return; }"),
    )];
    assert!(apply_ops(chain, &ok).is_ok());
}

#[test]
fn a_misspelt_function_given_as_a_value_gets_a_suggestion() {
    let src = "fn larger(a: &i64, b: &i64) -> bool {\n    return a > b;\n}\n\nfn main() uses io {\n    let mut v = [1, 2];\n    sort_by(&mut v, lager);\n    print(v);\n}\n";
    let found = check::check_project(&project_from(src).expect("parses"));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].message, "unknown function `lager`");
    let fix = found[0].fix.as_ref().expect("a suggestion");
    assert_eq!(fix.description, "did you mean `larger`?");
}

#[test]
fn names_of_other_languages_for_character_functions_are_understood() {
    let cases = [
        ("s.isalpha()", "s.is_letter()"),
        ("is_ascii_digit(s[0])", "is_digit(s[0])"),
        ("s.is_alphanumeric()", "s.is_letter() || s.is_digit()"),
        ("ord(s) > 0", "codes(s)[0]"),
        ("len(ljust(s, 5)) > 1", "pad_end(s, 5)"),
    ];
    for (theirs, ours) in cases {
        let src = format!("fn main() uses io {{\n    let s = \"x\";\n    print({theirs});\n}}\n");
        let found = check::check_project(&project_from(&src).expect("parses"));
        assert_eq!(found.len(), 1, "{theirs}");
        let fix = found[0].fix.as_ref().expect("a repair");
        assert_eq!(fix.patch[0].with.as_deref(), Some(ours));
    }
}

#[test]
fn a_template_given_to_print_text_is_put_together_first() {
    let src = "fn main() uses io {\n    print_text(\"{}, \", 1);\n}\n";
    let found = check::check_project(&project_from(src).expect("parses"));
    assert_eq!(found.len(), 1);
    let fix = found[0].fix.as_ref().expect("a repair");
    assert_eq!(
        fix.patch[0].with.as_deref(),
        Some("print_text(format(\"{}, \", 1))")
    );
}

#[test]
fn equally_close_suggestions_are_always_the_same_one() {
    // `c21` is one edit away from both `c22` and `c23`; hash-table order must not decide.
    let src =
        "fn main() uses io {\n    let c22: i64 = 1;\n    let c23: i64 = 2;\n    print(c21);\n}\n";
    let proj = project_from(src).expect("parses");
    let first = check::check_project(&proj);
    let fix = first[0]
        .fix
        .as_ref()
        .expect("a suggestion")
        .description
        .clone();
    assert_eq!(fix, "did you mean `c22`?");
    for _ in 0..50 {
        let again = check::check_project(&project_from(src).expect("parses"));
        assert_eq!(
            again[0].fix.as_ref().map(|f| f.description.as_str()),
            Some(fix.as_str())
        );
    }
}
