//! Property: `parse(print(tree)) == tree` and printing is idempotent, checked on
//! thousands of random trees (deterministic generator, no external crates).

use graft::ast::{Kind, Node};
use graft::parser::{parse_file, settle};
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
const CALLED: &[&str] = &["f", "print", "json::parse", "some", "Shape::Circle"];
const BIN_OPS: &[&str] = &[
    "||", "&&", "==", "!=", "<", "<=", ">", ">=", "|", "^", "&", "<<", ">>", "+", "-", "*", "/",
    "%",
];
const TYPES: &[&str] = &[
    "i64",
    "f64",
    "bool",
    "string",
    "[i64; 4]",
    "[bool; 4096]",
    "&[i64]",
    "&mut [bool]",
    "&string",
    "&mut vec<Pt>",
    "vec<i64>",
    "map<string, vec<option<T>>>",
    "result<unit, string>",
    "json::Value",
    "Pt",
    "dyn json::Shape",
    "vec<dyn Handler<Pt>>",
    "&mut dyn Shape",
];
const TRAITS: &[&str] = &["Shape", "json::Named", "Handler<vec<Pt>>"];
const STRUCT_NAMES: &[&str] = &["Pt", "Seg", "Big_One"];
const PATHS: &[&str] = &["a.b", "foo.bar.x1", "_t.a", "p.p.p.p"];
const FLOATS: &[&str] = &["0.5", "3.25", "100.0", "0.001"];
const CHARS: &[&str] = &["a", "'", "\"", "\\", "\n", "ư"];
const TEXTS: &[&str] = &[
    "",
    "hi",
    "tab\there",
    "line\nbreak",
    "quote \" and slash \\",
    "it's",
    "nul\0byte",
    "bell\x07 del\x7f",
    "ünïcode // not a comment",
    "braces { } ; [ ]",
];
const COMMENTS: &[&str] = &["note", "TODO: later", "", "a + b == c", "ünïcode ok"];

fn node(kind: Kind, val: impl Into<String>, kids: Vec<Node>) -> Node {
    Node::new(kind, val, kids)
}

fn pick(r: &mut Rng, from: &[&'static str]) -> &'static str {
    from[r.below(from.len())]
}

fn name(r: &mut Rng) -> &'static str {
    pick(r, NAMES)
}

fn comments(r: &mut Rng) -> Vec<String> {
    if !r.chance(20) {
        return Vec::new();
    }
    (0..=r.below(2))
        .map(|_| pick(r, COMMENTS).to_string())
        .collect()
}

fn array_expr(r: &mut Rng, depth: u32) -> Node {
    if r.chance(50) {
        let count = node(Kind::Int, (1 + r.below(4096)).to_string(), vec![]);
        node(Kind::ArrayRepeat, "", vec![expr(r, depth), count])
    } else {
        let elems = (0..r.below(4)).map(|_| expr(r, depth)).collect();
        node(Kind::ArrayLit, "", elems)
    }
}

fn struct_expr(r: &mut Rng, depth: u32) -> Node {
    let fields = (0..r.below(4))
        .map(|_| {
            let value = expr(r, depth);
            node(Kind::FieldInit, name(r), vec![value])
        })
        .collect();
    node(Kind::StructLit, pick(r, STRUCT_NAMES), fields)
}

/// A number, a character, a text or a truth value.
fn literal(r: &mut Rng) -> Node {
    match r.below(5) {
        0 => node(Kind::Int, r.below(1000).to_string(), vec![]),
        1 => node(Kind::Float, pick(r, FLOATS), vec![]),
        2 => node(Kind::Char, pick(r, CHARS), vec![]),
        3 => node(Kind::Str, pick(r, TEXTS), vec![]),
        _ => node(Kind::Bool, pick(r, &["true", "false"]), vec![]),
    }
}

/// The type of something that is kept, and not only lent.
fn kept(ty: &str) -> &str {
    match ty {
        "&[i64]" => "vec<i64>",
        "&string" => "string",
        ty => handed_over(ty),
    }
}

/// The type of a parameter, where an array is a list.
fn handed_over(ty: &str) -> &str {
    match ty {
        "[i64; 4]" => "vec<i64>",
        "[bool; 4096]" => "vec<bool>",
        ty => ty,
    }
}

/// `(a, b)`
fn tuple_of(values: Vec<Node>) -> Node {
    let name = format!("({})", ",".repeat(values.len() - 1));
    let parts = values.into_iter().enumerate();
    let parts = parts.map(|(i, v)| node(Kind::FieldInit, i.to_string(), vec![v]));
    node(Kind::StructLit, name, parts.collect())
}

/// `|a, (b, c)| value` or with a block.
fn lambda(r: &mut Rng, depth: u32) -> Node {
    let mut kids: Vec<Node> = (0..r.below(3))
        .map(|_| {
            let types = match r.chance(30) {
                true => vec![node(Kind::Type, "i64", vec![])],
                false => vec![],
            };
            let names = pick(r, &["a", "(b, c)", "_", "(a, (_, mut b))", "[a, b]"]);
            node(Kind::Bind, names, types)
        })
        .collect();
    kids.push(value_block(r, depth));
    node(Kind::Lambda, "", kids)
}

/// `'l: loop { .. break 'l value; .. }`
fn loop_value(r: &mut Rng, depth: u32) -> Node {
    let label = pick(r, &["", "outer"]);
    let mut body = block(r, depth.min(1));
    body.kids
        .push(node(Kind::Break, label, vec![expr(r, depth)]).with_comments(comments(r)));
    node(Kind::Loop, label, vec![body])
}

fn expr(r: &mut Rng, depth: u32) -> Node {
    if depth == 0 {
        return match r.below(3) {
            0 => literal(r),
            1 => node(Kind::Var, name(r), vec![]),
            _ => node(Kind::Var, pick(r, PATHS), vec![]),
        };
    }
    let depth = depth - 1;
    match r.below(20) {
        16 => lambda(r, depth),
        17 => {
            let values = (0..2 + r.below(2)).map(|_| expr(r, depth)).collect();
            tuple_of(values)
        }
        18 => loop_value(r, depth),
        19 => {
            let ends = vec![expr(r, depth), expr(r, depth)];
            let range = node(Kind::Range, pick(r, &["a..b", "a..=b"]), ends);
            node(Kind::Call, "f", vec![range])
        }
        0 | 1 => expr(r, 0),
        2 => node(Kind::Unary, pick(r, &["-", "!"]), vec![expr(r, depth)]),
        3 | 4 => {
            let op = pick(r, BIN_OPS);
            node(Kind::Binary, op, vec![expr(r, depth), expr(r, depth)])
        }
        5 => {
            let args = (0..r.below(4)).map(|_| expr(r, depth)).collect();
            node(Kind::Call, pick(r, CALLED), args)
        }
        6 => {
            let args = (0..=r.below(3)).map(|_| expr(r, depth)).collect();
            node(Kind::Call, format!(".{}", name(r)), args)
        }
        7 => node(Kind::Index, "", vec![expr(r, depth), expr(r, depth)]),
        8 => array_expr(r, depth),
        9 => {
            // After a variable a field is part of its path.
            let base = match r.below(3) {
                0 => node(Kind::Call, "f", vec![expr(r, depth)]),
                1 => node(Kind::Index, "", vec![expr(r, depth), expr(r, depth)]),
                _ => node(Kind::Try, "", vec![expr(r, depth)]),
            };
            node(Kind::Field, pick(r, &["x", "x.y", "a.b.c"]), vec![base])
        }
        10 => struct_expr(r, depth),
        11 => node(Kind::Try, "", vec![expr(r, depth)]),
        12 => if_value(r, depth),
        13 => {
            let mut kids = vec![expr(r, depth)];
            kids.extend((0..=r.below(2)).map(|_| arm(r, depth, true)));
            node(Kind::Match, "", kids)
        }
        14 => {
            let ty = node(
                Kind::Type,
                pick(r, &["dyn Shape", "dyn Handler<Pt>"]),
                vec![],
            );
            node(Kind::As, "", vec![expr(r, depth), ty])
        }
        _ => node(Kind::Ref, pick(r, &["&", "&mut"]), vec![expr(r, depth)]),
    }
}

/// A block whose last expression is its value.
fn value_block(r: &mut Rng, depth: u32) -> Node {
    let mut stmts: Vec<Node> = Vec::new();
    if r.chance(30) {
        stmts.push(stmt(r, 0));
    }
    stmts.push(expr(r, depth).with_comments(comments(r)));
    node(Kind::Block, "", stmts).with_end_comments(comments(r))
}

fn if_value(r: &mut Rng, depth: u32) -> Node {
    let last = if r.chance(30) && depth > 0 {
        if_value(r, depth - 1)
    } else {
        value_block(r, depth)
    };
    node(
        Kind::If,
        "",
        vec![expr(r, depth), value_block(r, depth), last],
    )
}

fn pattern(r: &mut Rng) -> Node {
    let int = |r: &mut Rng| {
        let n = node(Kind::Int, r.below(1000).to_string(), vec![]);
        if r.chance(30) {
            node(Kind::Unary, "-", vec![n])
        } else {
            n
        }
    };
    match r.below(8) {
        0 => int(r),
        1 => node(Kind::RangePattern, "", vec![int(r), int(r)]),
        2 => node(Kind::Str, pick(r, TEXTS), vec![]),
        3 => node(Kind::Pattern, "_", vec![]),
        4 => {
            // One that is made of names only is a name itself.
            let mut parts = vec![int(r), inner_pattern(r)];
            let name = match r.chance(30) {
                true => {
                    let rest = node(Kind::Pattern, graft::ast::REST, vec![]);
                    parts.insert(r.below(3) as usize, rest);
                    graft::ast::PARTS
                }
                false => "(,)",
            };
            node(Kind::Pattern, name, parts)
        }
        5 => {
            let mut fields: Vec<Node> = ["x", "y"][..=r.below(2)]
                .iter()
                .map(|f| node(Kind::FieldInit, *f, vec![inner_pattern(r)]))
                .collect();
            if r.chance(50) {
                fields.push(node(Kind::FieldInit, "..", vec![]));
            }
            node(Kind::Pattern, pick(r, &["Pt", "Shape::Circle"]), fields)
        }
        _ => {
            let inside = (0..r.below(3)).map(|_| inner_pattern(r)).collect();
            node(Kind::Pattern, pick(r, &["some", "Shape::Circle"]), inside)
        }
    }
}

/// A pattern for part of a value.
fn inner_pattern(r: &mut Rng) -> Node {
    if r.chance(60) {
        let names = pick(r, &["a", "b", "_", "mut c", "(a, _)"]);
        return node(Kind::Bind, names, vec![]);
    }
    let one = |r: &mut Rng| match pattern(r) {
        p if p.val == "_" => node(Kind::Bind, "_", vec![]),
        p => p,
    };
    match r.below(4) {
        0 => {
            // Alternatives that give names to anything are arms of their own by then.
            let plain = |r: &mut Rng| match one(r) {
                p if graft::ast::binding(&p).is_empty() => p,
                _ => node(Kind::Int, "7", vec![]),
            };
            let all = vec![plain(r), plain(r)];
            node(Kind::OneOf, "", all)
        }
        1 => {
            let name = pick(r, &["whole", "mut all"]);
            let what = match one(r) {
                p if p.kind == Kind::Bind => node(Kind::Bool, "true", vec![]),
                p => p,
            };
            let parts = vec![node(Kind::Bind, name, vec![]), what];
            node(Kind::Pattern, graft::ast::NAMED, parts)
        }
        _ => one(r),
    }
}

fn arm(r: &mut Rng, depth: u32, is_value: bool) -> Node {
    let mut kids: Vec<Node> = (0..=r.below(2)).map(|_| pattern(r)).collect();
    // Several patterns that give names to something are read as an arm for each.
    let has_names = |p: &Node| graft::ast::binding(p).iter().any(|b| b.val != "_");
    if kids.iter().any(has_names) {
        kids.truncate(1);
    }
    if r.chance(25) {
        kids.push(node(Kind::Guard, "", vec![expr(r, 1)]));
    }
    kids.push(if is_value {
        value_block(r, depth)
    } else {
        block(r, depth)
    });
    node(Kind::Arm, "", kids).with_comments(comments(r))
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

/// Something with an index or a call in it that a value can be stored in.
fn place(r: &mut Rng) -> Node {
    let base = node(Kind::Var, pick(r, PATHS), vec![]);
    let element = node(Kind::Index, "", vec![base, expr(r, 1)]);
    match r.below(3) {
        0 => element,
        1 => node(Kind::Index, "", vec![element, expr(r, 1)]),
        _ => node(Kind::Field, "x.y", vec![element]),
    }
}

fn stmt(r: &mut Rng, depth: u32) -> Node {
    let choice = if depth == 0 { r.below(6) } else { r.below(11) };
    let n = match choice {
        0 => {
            let ty = if r.chance(25) { "_" } else { pick(r, TYPES) };
            let mut init = expr(r, 2);
            // `&[1, 2]` as the value of a variable is the list, and `&f()` what `f` gives.
            let is_list = |n: &Node| matches!(n.kind, Kind::ArrayLit | Kind::ArrayRepeat);
            let is_made = |n: &Node| matches!(n.kind, Kind::Call | Kind::StructLit);
            let is_read = |r: &Node| is_list(&r.kids[0]) || r.val == "&" && is_made(&r.kids[0]);
            if init.kind == Kind::Ref && is_read(&init) {
                init = init.kids.swap_remove(0);
            }
            let (kind, names) = match r.below(5) {
                0 | 1 => (Kind::Let, name(r).to_string()),
                2 | 3 => (Kind::LetMut, name(r).to_string()),
                _ => (
                    Kind::LetTuple,
                    pick(r, &["(a, mut b)", "[a, (b, _)]"]).to_string(),
                ),
            };
            // Only another name for a place has a type that says it is lent.
            let ty = match init.kind == Kind::Ref && kind != Kind::LetMut {
                true => ty,
                false => kept(ty),
            };
            node(kind, names, vec![node(Kind::Type, ty, vec![]), init])
        }
        1 if r.chance(25) => {
            let value = expr(r, 2);
            let places = vec![node(Kind::Var, name(r), vec![]), place(r), value];
            node(Kind::AssignTuple, "", places)
        }
        1 => {
            let target = if r.chance(30) {
                pick(r, PATHS)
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
        3 => {
            // An `if` or a `match` there is a statement of its own.
            let value = match expr(r, 2) {
                v if matches!(v.kind, Kind::If | Kind::Match) => node(Kind::Try, "", vec![v]),
                v => v,
            };
            node(Kind::ExprStmt, "", vec![value])
        }
        4 => {
            let op = pick(r, &["", "+", "-", "*", "/", "%"]);
            node(Kind::AssignIndex, op, vec![place(r), expr(r, 2)])
        }
        5 if r.chance(50) => node(Kind::Break, pick(r, &["", "l"]), vec![]),
        5 => node(Kind::Continue, pick(r, &["", "l"]), vec![]),
        7 if r.chance(40) => {
            let inner = node(Kind::While, "", vec![expr(r, 2), block(r, depth - 1)]);
            node(Kind::Labeled, "l", vec![inner])
        }
        6 => bare_if(r, depth - 1),
        7 => node(Kind::While, "", vec![expr(r, 2), block(r, depth - 1)]),
        8 => {
            let kids = vec![expr(r, 2), expr(r, 2), block(r, depth - 1)];
            node(Kind::ForRange, name(r), kids)
        }
        9 => {
            let vars = pick(r, &["x", "k, v"]);
            node(Kind::ForEach, vars, vec![expr(r, 2), block(r, depth - 1)])
        }
        _ => {
            let mut kids = vec![expr(r, 2)];
            kids.extend((0..r.below(4)).map(|_| arm(r, depth - 1, false)));
            node(Kind::Match, "", kids)
        }
    };
    n.with_comments(comments(r))
}

fn typed(r: &mut Rng, kind: Kind, name: String) -> Node {
    let ty = pick(r, TYPES);
    // Parameters are called `p0` and so on, and only they can be lent.
    let ty = if name.starts_with('p') {
        handed_over(ty)
    } else {
        kept(ty)
    };
    node(kind, name, vec![node(Kind::Type, ty, vec![])])
}

/// The names of some traits.
fn traits(r: &mut Rng) -> Vec<Node> {
    let count = r.below(TRAITS.len() + 1);
    let all = TRAITS[..count].iter();
    all.map(|t| node(Kind::Type, *t, vec![])).collect()
}

/// What a trait asks for, which stands between its braces.
fn trait_decl(r: &mut Rng) -> Node {
    let mut kids = vec![node(Kind::Bounds, "", traits(r))];
    for i in 0..r.below(4) {
        let asked = match r.below(5) {
            0 => {
                let ty = node(Kind::Type, kept(pick(r, TYPES)), vec![]);
                node(Kind::Const, format!("C{i}"), vec![ty])
            }
            1 => node(Kind::TypeParam, format!("T{i}"), vec![]),
            _ => {
                let mut f = function(r);
                f.kids.remove(3);
                f.val = format!("m{i}");
                f.comments.clear();
                f
            }
        };
        kids.push(asked.with_comments(comments(r)));
    }
    generics(r, &mut kids, false);
    node(Kind::Trait, "Shape", kids)
        .with_comments(comments(r))
        .with_end_comments(comments(r))
}

/// The type parameters of an item, if it gets some, as its last child. Those of a function
/// can have to have some traits.
fn generics(r: &mut Rng, kids: &mut Vec<Node>, of_function: bool) {
    if r.chance(25) {
        let params = ["T", "U"][..=r.below(2)]
            .iter()
            .map(|t| {
                let bounds = if of_function { traits(r) } else { Vec::new() };
                node(Kind::TypeParam, *t, bounds)
            })
            .collect();
        kids.push(node(Kind::Generics, "", params));
    }
}

fn function(r: &mut Rng) -> Node {
    let params = (0..r.below(4))
        .map(|i| {
            let kind = if r.chance(20) {
                Kind::ParamMut
            } else {
                Kind::Param
            };
            let mut p = typed(r, kind, format!("p{i}"));
            // What is lent has no `mut` of its own.
            if p.kids[0].val.starts_with('&') {
                p.kind = Kind::Param;
            }
            p
        })
        .collect();
    let ret = pick(r, &["unit", "i64", "bool", "vec<string>"]);
    let effects = (0..r.below(3))
        .map(|_| node(Kind::Effect, pick(r, &["io", "net"]), vec![]))
        .collect();
    let mut kids = vec![
        node(Kind::Params, "", params),
        node(Kind::Type, ret, vec![]),
        node(Kind::Effects, "", effects),
        block(r, 2),
    ];
    generics(r, &mut kids, true);
    node(Kind::Fn, pick(r, FN_NAMES), kids).with_comments(comments(r))
}

fn struct_decl(r: &mut Rng) -> Node {
    let mut kids: Vec<Node> = (0..r.below(4))
        .map(|i| typed(r, Kind::Param, format!("f{i}")).with_comments(comments(r)))
        .collect();
    generics(r, &mut kids, false);
    node(Kind::Struct, pick(r, STRUCT_NAMES), kids)
        .with_comments(comments(r))
        .with_end_comments(comments(r))
}

fn enum_decl(r: &mut Rng) -> Node {
    let mut kids: Vec<Node> = (0..r.below(4))
        .map(|i| {
            let has_names = r.chance(30);
            let types = (0..r.below(3))
                .map(|k| match has_names {
                    true => typed(r, Kind::Param, format!("v{k}")),
                    false => node(Kind::Type, kept(pick(r, TYPES)), vec![]),
                })
                .collect();
            node(Kind::Variant, format!("V{i}"), types).with_comments(comments(r))
        })
        .collect();
    generics(r, &mut kids, false);
    node(Kind::Enum, "Shape", kids)
        .with_comments(comments(r))
        .with_end_comments(comments(r))
}

fn item(r: &mut Rng) -> Node {
    match r.below(11) {
        0 | 1 => struct_decl(r),
        10 => trait_decl(r),
        2 => enum_decl(r),
        3 => {
            let ty = kept(pick(r, TYPES));
            let kids = vec![node(Kind::Type, ty, vec![]), expr(r, 2)];
            node(Kind::Const, "LIMIT", kids).with_comments(comments(r))
        }
        _ => function(r),
    }
}

/// The first place where two trees differ.
fn difference(a: &Node, b: &Node) -> String {
    let is_same = a.kind == b.kind && a.val == b.val && a.kids.len() == b.kids.len();
    let deeper = a.kids.iter().zip(&b.kids).find(|(x, y)| !x.same_tree(y));
    match deeper {
        Some((x, y)) if is_same => format!("in a {}: {}", a.kind.name(), difference(x, y)),
        _ => format!("made: {a:?}\nread: {b:?}"),
    }
}

#[test]
fn parse_of_print_is_the_same_tree_and_printing_is_idempotent() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    for case in 0..2000 {
        let mut items: Vec<Node> = (0..=r.below(3)).map(|_| item(&mut r)).collect();
        items.iter_mut().for_each(settle);
        let end_comments = comments(&mut r);
        let text = print_file(&items, &end_comments);
        let parsed = match parse_file(&text, 0) {
            Ok(p) => p,
            Err(e) => panic!(
                "case {case}: printed text does not parse ({}): {} at line {}\n{text}",
                e.code,
                e.msg,
                text[..e.start as usize].lines().count()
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
                "case {case}: tree changed after print+parse\n{text}\n{}",
                difference(a, b)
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
fn a_comment_goes_above_what_it_is_about() {
    let formatted = |src: &str| {
        let parsed = parse_file(src, 0).expect("parses");
        print_file(&parsed.items, &parsed.end_comments)
    };
    let written = "\
// What this file is about.

/* The size,
 * in cells. */
const N: i64 = 5; // five

#[derive(Debug, Clone)]
struct P { // a point
    x: i64, // left
    y: i64,
    // no more
}

fn add(
    a: i64, // the first
    // about b
    b: i64,
) -> i64 {
    a + b // the sum
}

fn main() uses io { // starts
    let p = P { // made here
        x: 1,
        y: 2,
    }; // done
    if p.x > 1 { // big
        print(p.x); // shown
    } // end of if
    // otherwise
    else {
        // nothing
    }
    match p.y {
        1 => print(1), // one
        _ => {}
        // the end
    } // match done
    // before the brace
}
// The end.
";
    let canonical = "\
// What this file is about.

// The size,
// in cells.
// five
const N: i64 = 5;

struct P {
    // a point
    // left
    x: i64,
    y: i64,
    // no more
}

// the first
// about b
fn add(a: i64, b: i64) -> i64 {
    // the sum
    a + b
}

fn main() {
    // starts
    // made here
    // done
    let p = P { x: 1, y: 2 };
    // end of if
    // otherwise
    if p.x > 1 {
        // big
        // shown
        print(p.x);
    } else {
        // nothing
    }
    // match done
    match p.y {
        // one
        1 => print(1),
        _ => {}
        // the end
    }
    // before the brace
}

// The end.
";
    assert_eq!(formatted(written), canonical);
    assert_eq!(formatted(canonical), canonical);
    let open = parse_file("fn f() {} /* no end", 0).expect_err("must reject");
    assert_eq!(open.code, "E0007");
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
    assert_eq!(code("let a = \"raw\u{1}byte\";"), "E0007");
    assert_eq!(code("let a: [i64; 0] = [1];"), "E0008");
    assert_eq!(code("let a: [i64] = [1];"), "E0005");
    assert_eq!(code("let a: vec = [1];"), "E0005");
    assert_eq!(code("let a = 'ab';"), "E0007");
    assert_eq!(code("let a.b = 1;"), "E0009");
    assert_eq!(code("let a = p.x { x: 1 };"), "E0009");
    assert_eq!(code("let a = [1 2];"), "E0002");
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
        fn f(p: Pt, on: bool) -> Pt {\n    if on { return Pt { x: p.x, y: 1 }; }\n    p.y = p.x;\n    p\n}\n";
    assert_eq!(print_file(&parsed.items, &parsed.end_comments), want);
    let again = parse_file(want, 0).expect("canonical text parses");
    assert!(parsed
        .items
        .iter()
        .zip(&again.items)
        .all(|(a, b)| a.same_tree(b)));
}

/// A session numbers the lines of a function without its text, and a program names them in
/// its errors.
#[test]
fn the_lines_of_a_tree_are_those_of_its_text() {
    fn lines(n: &Node, first: u32, out: &mut Vec<(String, u32)>) {
        out.push((format!("{} {}", n.kind.name(), n.val), n.line.get() - first));
        n.kids.iter().for_each(|k| lines(k, first, out));
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut seen = 0;
    for folder in [
        "tests/programs",
        "samples",
        "samples/json",
        "samples/csv-report",
    ] {
        for file in std::fs::read_dir(root.join(folder)).expect("a folder") {
            let path = file.expect("a file").path();
            if path.extension().is_none_or(|e| e != "gft") {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("a program");
            let parsed = parse_file(&source.replace("\r\n", "\n"), 0).expect("parses");
            for item in &parsed.items {
                let text = print_file(std::slice::from_ref(item), &[]);
                let read = parse_file(&text, 0).expect("parses again").items;
                graft::printer::number_lines(item);
                let (mut noted, mut there) = (Vec::new(), Vec::new());
                lines(item, item.line.get(), &mut noted);
                lines(&read[0], read[0].line.get(), &mut there);
                let wrong = noted.iter().zip(&there).find(|(a, b)| a != b);
                assert_eq!(wrong, None, "{}\n{text}", path.display());
                seen += 1;
            }
        }
    }
    assert!(seen > 200, "{seen}");
}

/// One more than the greatest `i64` is written so that it is read as the same again.
#[test]
fn a_number_past_an_i64_prints_and_parses_back_to_itself() {
    for number in [
        "9223372036854775808u64",
        "9223372036854775808",
        "9223372036854775808u128",
        "-9223372036854775808i128",
        "-9223372036854775808",
        "18446744073709551615u64",
        "0x8000_0000_0000_0000usize",
        "-128i8",
    ] {
        let text = format!("fn f() {{ let x = {number}; print(x); }}\n");
        let first = parse_file(&text, 0).expect("it parses");
        let printed = print_file(&first.items, &[]);
        let second = parse_file(&printed, 0).expect("what is printed parses");
        let same = first.items[0].hash() == second.items[0].hash();
        assert!(same, "{number} as {printed}");
    }
}
