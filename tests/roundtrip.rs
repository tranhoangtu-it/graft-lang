//! Property: `parse(print(tree)) == tree` and printing is idempotent, checked on
//! thousands of random trees (deterministic generator, no external crates).

use graft::ast::{Kind, Node};
use graft::parser::parse_file;
use graft::printer::print_file;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

const NAMES: &[&str] = &["a", "b", "c", "foo", "bar", "x1", "_t"];
const FN_NAMES: &[&str] = &["f", "g", "h", "main", "helper"];
const BIN_OPS: &[&str] = &[
    "||", "&&", "==", "!=", "<", "<=", ">", ">=", "+", "-", "*", "/", "%",
];
const TYPES: &[&str] = &[
    "i64",
    "bool",
    "text",
    "[i64; 4]",
    "[bool; 4096]",
    "&[i64]",
    "&mut [bool]",
    "Pt",
];
const STRUCT_NAMES: &[&str] = &["Pt", "Seg", "Big_One"];
const PATHS: &[&str] = &["a.b", "foo.bar.x1", "_t.a", "p.p.p.p"];
const TEXTS: &[&str] = &[
    "",
    "hi",
    "tab\there",
    "line\nbreak",
    "quote \" and slash \\",
    "nul\0byte",
    "bell\x07 del\x7f",
    "ünïcode // not a comment",
    "braces { } ; [ ]",
];
const COMMENTS: &[&str] = &["note", "TODO: later", "", "a + b == c", "ünïcode ok"];

fn node(kind: Kind, val: impl Into<String>, kids: Vec<Node>) -> Node {
    Node::new(kind, val, kids)
}

fn name(r: &mut Rng) -> &'static str {
    NAMES[r.below(NAMES.len())]
}

fn comments(r: &mut Rng) -> Vec<String> {
    if !r.chance(20) {
        return Vec::new();
    }
    (0..=r.below(2))
        .map(|_| COMMENTS[r.below(COMMENTS.len())].to_string())
        .collect()
}

fn array_expr(r: &mut Rng, depth: u32) -> Node {
    if r.chance(50) {
        let count = node(Kind::Int, (1 + r.below(4096)).to_string(), vec![]);
        node(Kind::ArrayRepeat, "", vec![expr(r, depth), count])
    } else {
        let elems = (0..=r.below(3)).map(|_| expr(r, depth)).collect();
        node(Kind::ArrayLit, "", elems)
    }
}

fn struct_expr(r: &mut Rng, depth: u32) -> Node {
    let fields = (0..=r.below(3))
        .map(|_| {
            let value = expr(r, depth);
            node(Kind::FieldInit, name(r), vec![value])
        })
        .collect();
    node(
        Kind::StructLit,
        STRUCT_NAMES[r.below(STRUCT_NAMES.len())],
        fields,
    )
}

fn expr(r: &mut Rng, depth: u32) -> Node {
    let pick = if depth == 0 { r.below(3) } else { r.below(12) };
    match pick {
        0 => node(Kind::Int, r.below(1000).to_string(), vec![]),
        1 => node(
            Kind::Bool,
            if r.chance(50) { "true" } else { "false" },
            vec![],
        ),
        2 => node(Kind::Var, name(r), vec![]),
        3 => {
            let op = if r.chance(50) { "-" } else { "!" };
            node(Kind::Unary, op, vec![expr(r, depth - 1)])
        }
        4 => {
            let op = BIN_OPS[r.below(BIN_OPS.len())];
            node(
                Kind::Binary,
                op,
                vec![expr(r, depth - 1), expr(r, depth - 1)],
            )
        }
        5 => {
            let argc = r.below(4);
            let args = (0..argc).map(|_| expr(r, depth - 1)).collect();
            node(Kind::Call, name(r), args)
        }
        6 => node(Kind::Str, TEXTS[r.below(TEXTS.len())], vec![]),
        7 => node(Kind::Index, name(r), vec![expr(r, depth - 1)]),
        8 => array_expr(r, depth - 1),
        9 => node(Kind::Var, PATHS[r.below(PATHS.len())], vec![]),
        10 => struct_expr(r, depth - 1),
        _ => {
            let kw = if r.chance(50) { "&" } else { "&mut" };
            node(Kind::Ref, kw, vec![node(Kind::Var, name(r), vec![])])
        }
    }
}

fn block(r: &mut Rng, depth: u32) -> Node {
    let n = r.below(4);
    let stmts = (0..n).map(|_| stmt(r, depth)).collect();
    node(Kind::Block, "", stmts).with_end_comments(comments(r))
}

/// An `if` without leading comments: the form that can follow `else`.
fn bare_if(r: &mut Rng, depth: u32) -> Node {
    let mut kids = vec![expr(r, 2), block(r, depth)];
    match r.below(3) {
        0 => {}
        1 => kids.push(block(r, depth)),
        _ => kids.push(bare_if(r, depth)),
    }
    node(Kind::If, "", kids)
}

fn stmt(r: &mut Rng, depth: u32) -> Node {
    let pick = if depth == 0 { r.below(5) } else { r.below(7) };
    let n = match pick {
        0 => {
            let ty = if r.chance(25) {
                "_"
            } else {
                TYPES[r.below(TYPES.len())]
            };
            let kind = if r.chance(50) {
                Kind::Let
            } else {
                Kind::LetMut
            };
            node(
                kind,
                name(r),
                vec![node(Kind::Type, ty, vec![]), expr(r, 2)],
            )
        }
        1 => {
            let target = if r.chance(30) {
                PATHS[r.below(PATHS.len())]
            } else {
                name(r)
            };
            node(Kind::Assign, target, vec![expr(r, 2)])
        }
        2 => {
            let kids = if r.chance(50) {
                vec![]
            } else {
                vec![expr(r, 2)]
            };
            node(Kind::Return, "", kids)
        }
        3 => node(Kind::ExprStmt, "", vec![expr(r, 2)]),
        4 => node(Kind::AssignIndex, name(r), vec![expr(r, 2), expr(r, 2)]),
        5 => bare_if(r, depth - 1),
        _ => node(Kind::While, "", vec![expr(r, 2), block(r, depth - 1)]),
    };
    n.with_comments(comments(r))
}

fn function(r: &mut Rng) -> Node {
    let params = (0..r.below(4))
        .map(|i| {
            let ty = TYPES[r.below(TYPES.len())];
            node(
                Kind::Param,
                format!("p{i}"),
                vec![node(Kind::Type, ty, vec![])],
            )
        })
        .collect();
    let ret = ["unit", "i64", "bool", "text"][r.below(4)];
    let effects = (0..r.below(3))
        .map(|_| node(Kind::Effect, ["io", "net"][r.below(2)], vec![]))
        .collect();
    let body = block(r, 2);
    node(
        Kind::Fn,
        FN_NAMES[r.below(FN_NAMES.len())],
        vec![
            node(Kind::Params, "", params),
            node(Kind::Type, ret, vec![]),
            node(Kind::Effects, "", effects),
            body,
        ],
    )
    .with_comments(comments(r))
}

fn struct_decl(r: &mut Rng) -> Node {
    let fields = (0..r.below(4))
        .map(|i| {
            let ty = TYPES[r.below(TYPES.len())];
            node(
                Kind::Param,
                format!("f{i}"),
                vec![node(Kind::Type, ty, vec![])],
            )
            .with_comments(comments(r))
        })
        .collect();
    node(
        Kind::Struct,
        STRUCT_NAMES[r.below(STRUCT_NAMES.len())],
        fields,
    )
    .with_comments(comments(r))
    .with_end_comments(comments(r))
}

#[test]
fn parse_of_print_is_the_same_tree_and_printing_is_idempotent() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    for case in 0..2000 {
        let items: Vec<Node> = (0..=r.below(3))
            .map(|_| {
                if r.chance(30) {
                    struct_decl(&mut r)
                } else {
                    function(&mut r)
                }
            })
            .collect();
        let end_comments = comments(&mut r);
        let text = print_file(&items, &end_comments);
        let parsed = match parse_file(&text, 0) {
            Ok(p) => p,
            Err(e) => panic!(
                "case {case}: printed text does not parse ({}): {}\n{text}",
                e.code, e.msg
            ),
        };
        assert_eq!(
            parsed.items.len(),
            items.len(),
            "case {case}: function count\n{text}"
        );
        for (a, b) in items.iter().zip(&parsed.items) {
            assert!(
                a.same_tree(b),
                "case {case}: tree changed after print+parse\n{text}"
            );
        }
        assert_eq!(
            parsed.end_comments, end_comments,
            "case {case}: end comments\n{text}"
        );
        assert_eq!(
            print_file(&parsed.items, &parsed.end_comments),
            text,
            "case {case}: not idempotent"
        );
    }
}

#[test]
fn hash_ignores_comments_and_spans_but_not_content() {
    let plain = parse_file("fn f() { let a: i64 = 1; }\n", 0).expect("parses");
    let noisy = parse_file(
        "// doc\nfn f() {\n    // why\n    let   a : i64 = 1 ;\n}\n",
        0,
    )
    .expect("parses");
    let other = parse_file("fn f() { let a: i64 = 2; }\n", 0).expect("parses");
    assert_eq!(plain.items[0].hash(), noisy.items[0].hash());
    assert_ne!(plain.items[0].hash(), other.items[0].hash());
}

#[test]
fn comments_in_odd_places_are_rejected_not_dropped() {
    let err =
        parse_file("fn f() {\n    let a: i64 = 1 + // oops\n 2;\n}\n", 0).expect_err("must reject");
    assert_eq!(err.code, "E0004");
}

#[test]
fn string_literals_decode_and_print_in_one_canonical_form() {
    let src = "fn f() {\n    let a = \"tab\\there \\x41 \\\\ \\\"q\\\"\";\n}\n";
    let parsed = parse_file(src, 0).expect("parses");
    let init = &parsed.items[0].kids[3].kids[0].kids[1];
    assert_eq!(init.kind, Kind::Str);
    assert_eq!(init.val, "tab\there A \\ \"q\"");
    let printed = print_file(&parsed.items, &parsed.end_comments);
    assert!(
        printed.contains("\"tab\\there A \\\\ \\\"q\\\"\""),
        "{printed}"
    );
}

#[test]
fn bad_string_literals_and_array_syntax_are_rejected_with_a_code() {
    let code = |body: &str| {
        parse_file(&format!("fn f() {{ {body} }}"), 0)
            .expect_err("must reject")
            .code
    };
    assert_eq!(code("let a = \"open;"), "E0007");
    assert_eq!(code("let a = \"bad \\q escape\";"), "E0007");
    assert_eq!(code("let a = \"bad \\x9z\";"), "E0007");
    assert_eq!(code("let a = \"high \\xff\";"), "E0007");
    assert_eq!(code("let a = \"raw\ttab\";"), "E0007");
    assert_eq!(code("let a = [0; 0];"), "E0008");
    assert_eq!(code("let a = [0; 4097];"), "E0008");
    assert_eq!(code("let a: [i64; 0] = [1];"), "E0008");
    assert_eq!(code("let a: [text; 2] = [1];"), "E0005");
    assert_eq!(code("let a.b = 1;"), "E0009");
    assert_eq!(code("a.b[0] = 1;"), "E0009");
    assert_eq!(code("a.b(1);"), "E0009");
    assert_eq!(code("let a = p.x { x: 1 };"), "E0009");
    assert_eq!(code("let a = [];"), "E0002");
    assert_eq!(code("let a = [1; n];"), "E0002");
    let too_long = vec!["0"; 4097].join(", ");
    assert_eq!(code(&format!("let a = [{too_long}];")), "E0008");
    let too_long_text = "x".repeat(graft::lexer::MAX_TEXT_BYTES + 1);
    assert_eq!(code(&format!("let a = \"{too_long_text}\";")), "E0007");
}

#[test]
fn structs_print_in_one_canonical_form_and_literals_do_not_swallow_blocks() {
    let src = "// a point\nstruct Pt{x:i64,\n// vertical\ny:i64}\nstruct Empty {}\n\
        fn f(p: Pt, on: bool) -> Pt {\n if on { return Pt{x:p.x,y:1,}; }\n p.y = p.x;\n return p;\n}\n";
    let parsed = parse_file(src, 0).expect("parses");
    assert_eq!(parsed.items[0].kind, Kind::Struct);
    assert_eq!(parsed.items[0].kids.len(), 2);
    assert_eq!(parsed.items[1].kids.len(), 0);
    let want = "// a point\nstruct Pt {\n    x: i64,\n    // vertical\n    y: i64,\n}\n\n\
        struct Empty {}\n\n\
        fn f(p: Pt, on: bool) -> Pt {\n    if on {\n        return Pt { x: p.x, y: 1 };\n    }\n    p.y = p.x;\n    return p;\n}\n";
    assert_eq!(print_file(&parsed.items, &parsed.end_comments), want);
    let again = parse_file(want, 0).expect("canonical text parses");
    assert!(parsed
        .items
        .iter()
        .zip(&again.items)
        .all(|(a, b)| a.same_tree(b)));
}
