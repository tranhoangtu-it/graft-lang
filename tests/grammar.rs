//! Whatever the parser accepts, the printer writes so that it reads the same.

mod common;

use graft::ast::Node;
use graft::parser::parse_file;
use graft::printer::print_file;

struct R(u64);
impl R {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pct(&mut self, p: usize) -> bool {
        self.below(100) < p
    }
    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[self.below(xs.len())]
    }
}

const NAMES: &[&str] = &[
    "a", "b", "x", "loop", "as", "self", "pub", "unit", "vec", "i64", "some", "none", "print",
    "format", "T", "_", "__x", "impl", "use", "string", "map", "len",
];
const PATHS: &[&str] = &[
    "a.b", "a.b.c", "m::f", "m::T::V", "a.loop", "m::x.y", "loop.a", "f64::PI", "a.as",
];

fn name(r: &mut R) -> String {
    if r.pct(75) {
        r.pick(NAMES).into()
    } else {
        r.pick(PATHS).into()
    }
}

fn lit(r: &mut R) -> String {
    r.pick(&[
        "0",
        "007",
        "1_000",
        "0xFF",
        "0XfF",
        "0b101",
        "0B1",
        "1.0",
        "1.50",
        "1e3",
        "1E-3",
        "2e10",
        "1e300",
        "1e-300",
        "0.1",
        "123456789012345678.0",
        "9223372036854775808",
        "0x8000000000000000",
        "'a'",
        "'\\''",
        "'\"'",
        "'\\n'",
        "'\\u{1F600}'",
        "'😀'",
        "'\\x7f'",
        "\"\"",
        "\"{a}\"",
        "\"{a.b:>5} {}\"",
        "\"{{a}}\"",
        "\"{\"",
        "\"\\u{202e}x\"",
        "\"\\u{85}\\u{2028}\"",
        "\"\\u{0}\\x01\"",
        "\"a // b\"",
        "\"\\\\\"",
        "\"'\"",
        "true",
        "false",
        "5.0e-324",
        "1.7976931348623157e308",
    ])
    .into()
}

fn sp(r: &mut R) -> &'static str {
    ["", " ", "\n", " \t"][r.below(4)]
}

fn expr(r: &mut R, d: usize) -> String {
    if d == 0 {
        return if r.pct(50) { name(r) } else { lit(r) };
    }
    let d = d - 1;
    match r.below(26) {
        0..=2 => {
            let op = r.pick(&[
                "||", "&&", "==", "!=", "<", "<=", ">", ">=", "|", "^", "&", "<<", ">>", "+", "-",
                "*", "/", "%",
            ]);
            format!("{} {op} {}", expr(r, d), expr(r, d))
        }
        3 | 4 => format!("({})", expr(r, d)),
        5 => format!("-{}{}", sp(r), expr(r, d)),
        6 => format!("!{}", expr(r, d)),
        7 => format!("&{}{}", sp(r), expr(r, d)),
        8 => format!("&mut {}", expr(r, d)),
        9 => format!("*{}", expr(r, d)),
        10 | 11 => {
            let n = name(r);
            let k = r.below(4);
            let a: Vec<String> = (0..k).map(|_| expr(r, d)).collect();
            let t = if k > 0 && r.pct(30) { "," } else { "" };
            format!("{n}({}{t})", a.join(", "))
        }
        12 | 13 => {
            let n = r.pick(&["f", "a.f", "len", "loop", "as", "print"]);
            format!(
                "{}{}.{n}({})",
                expr(r, d),
                sp(r),
                if r.pct(50) { expr(r, d) } else { String::new() }
            )
        }
        14 => format!("{}[{}]", expr(r, d), expr(r, d)),
        15 => format!("{}?", expr(r, d)),
        16 => format!("{}.{}", expr(r, d), r.pick(&["a", "a.b", "loop"])),
        17 => format!("{} as {}", expr(r, d), r.pick(&["i64", "f64"])),
        18 => {
            let k = r.below(4);
            let a: Vec<String> = (0..k).map(|_| expr(r, d)).collect();
            format!("[{}]", a.join(","))
        }
        19 => format!("[{}; {}]", expr(r, d), expr(r, d)),
        20 => {
            let k = r.below(4);
            let a: Vec<String> = (0..k)
                .map(|_| {
                    let n = r.pick(&["a", "b", "x"]);
                    if r.pct(40) {
                        n.to_string()
                    } else {
                        format!("{n}: {}", expr(r, d))
                    }
                })
                .collect();
            format!("{} {{ {} }}", r.pick(&["P", "m::P", "a"]), a.join(", "))
        }
        21 | 22 => {
            let c = expr(r, d);
            format!(
                "if {c} {{ {} }} else {}",
                tail(r, d),
                if r.pct(30) {
                    format!(
                        "if {} {{ {} }} else {{ {} }}",
                        expr(r, d),
                        tail(r, d),
                        tail(r, d)
                    )
                } else {
                    format!("{{ {} }}", tail(r, d))
                }
            )
        }
        23 => format!(
            "if let {} = {} {{ {} }} else {{ {} }}",
            pattern(r),
            expr(r, d),
            tail(r, d),
            tail(r, d)
        ),
        24 => {
            let k = r.below(3);
            let arms: Vec<String> = (0..=k).map(|_| arm(r, d)).collect();
            format!("match {} {{ {} }}", expr(r, d), arms.join(""))
        }
        _ => lit(r),
    }
}

fn comment(r: &mut R) -> String {
    if r.pct(12) {
        format!(
            "\n//{}\n",
            r.pick(&[
                " one",
                "",
                " ",
                "/ doc",
                "! inner",
                "!",
                "  two spaces",
                "\ttab",
                "x",
                " \u{a0}",
                "//// many",
                " trailing  ",
                "! ! x",
                " /a",
                "!/ x"
            ])
        )
    } else {
        String::new()
    }
}

fn tail(r: &mut R, d: usize) -> String {
    let mut s = String::new();
    for _ in 0..r.below(2) {
        s.push_str(&comment(r));
        s.push_str(&stmt(r, d));
        s.push('\n');
    }
    s.push_str(&comment(r));
    if r.pct(85) {
        s.push_str(&expr(r, d));
    }
    s.push_str(&comment(r));
    s
}

fn pattern(r: &mut R) -> String {
    match r.below(10) {
        0 => "_".into(),
        1 => "-5".into(),
        2 => "'a'..='z'".into(),
        3 => "-0x10..=1_0".into(),
        4 => "\"{x}\"".into(),
        5 => "true".into(),
        6 => "some(x)".into(),
        7 => "m::E::V(a, _,)".into(),
        8 => "none()".into(),
        _ => r.pick(&["x", "LIMIT", "E::V", "a.b", "loop"]).into(),
    }
}

fn arm(r: &mut R, d: usize) -> String {
    let mut p = if r.pct(20) {
        "| ".to_string()
    } else {
        String::new()
    };
    p.push_str(&pattern(r));
    if r.pct(25) {
        p.push_str(" | ");
        p.push_str(&pattern(r));
    }
    let c = comment(r);
    match r.below(6) {
        0 | 1 => format!("{c}{p} => {},", expr(r, d)),
        2 => format!(
            "{c}{p} => {{ {} }}{}",
            tail(r, d),
            if r.pct(50) { "," } else { "" }
        ),
        3 => format!(
            "{c}{p} => {},",
            r.pick(&[
                "return", "break", "continue", "return 1", "x = 1", "x += 1", "x[0] = 1", "x.y = 2"
            ])
        ),
        4 => format!("{c}{p} => {{}}"),
        _ => format!("{c}{p} => {{ {} }}", stmt(r, d)),
    }
}

fn ty(r: &mut R) -> String {
    r.pick(&[
        "i64",
        "vec<vec<i64>>",
        "map<string,vec<T>>",
        "&[i64]",
        "&mut [T]",
        "[[i64;2];3]",
        "fn(i64)->i64",
        "fn(&T,&mut U)",
        "()",
        "(i64)",
        "option<()>",
        "fn()->fn()->i64",
        "&&i64",
        "m::T<i64>",
        "_",
        "loop",
        "result<unit,string>",
        "&fn(i64)",
        "vec<&i64>",
        "fn(fn()->i64)->bool",
    ])
    .into()
}

fn stmt(r: &mut R, d: usize) -> String {
    let e = |r: &mut R| expr(r, d.min(2));
    let inner = |r: &mut R| {
        let k = r.below(3);
        let mut s = String::new();
        for _ in 0..k {
            s.push_str(&comment(r));
            s.push_str(&if d > 0 { stmt(r, d - 1) } else { "f();".into() });
            s.push('\n');
        }
        s.push_str(&comment(r));
        s
    };
    match r.below(18) {
        0 | 1 => {
            let m = if r.pct(40) { "mut " } else { "" };
            let n = r.pick(NAMES);
            let t = if r.pct(40) {
                format!(": {}", ty(r))
            } else {
                String::new()
            };
            format!("let {m}{n}{t} = {};", e(r))
        }
        2 => format!("{} = {};", name(r), e(r)),
        3 => format!(
            "{} {} {};",
            name(r),
            r.pick(&["+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>="]),
            e(r)
        ),
        4 => {
            let n = name(r);
            let op = r.pick(&["+", "&&", "==", "|", "<", "%"]);
            format!("{n} = {n} {op} {};", e(r))
        }
        5 => format!(
            "{}[{}] {} {};",
            name(r),
            e(r),
            r.pick(&["=", "+=", "|=", ">>="]),
            e(r)
        ),
        6 => format!("{};", e(r)),
        7 => format!("({});", e(r)),
        8 => format!(
            "if {} {{ {} }}{}",
            e(r),
            inner(r),
            if r.pct(30) { ";" } else { "" }
        ),
        9 => format!(
            "if {} {{ {} }} else if {} {{ {} }} else {{ {} }}",
            e(r),
            inner(r),
            e(r),
            inner(r),
            inner(r)
        ),
        10 => format!("while {} {{ {} }}", e(r), inner(r)),
        11 => format!(
            "for {} in {}..{}{} {{ {} }}",
            r.pick(NAMES),
            e(r),
            if r.pct(40) { "=" } else { "" },
            e(r),
            inner(r)
        ),
        12 => format!(
            "for {} in {} {{ {} }}",
            r.pick(&["x", "(i, x)", "k, v", "loop"]),
            e(r),
            inner(r)
        ),
        13 => format!("loop {{ {} }}", inner(r)),
        14 => format!("while let {} = {} {{ {} }}", pattern(r), e(r), inner(r)),
        15 => format!(
            "let {} = {} else {{ {} }};",
            r.pick(&["some(x)", "[a, b]", "[x]"]),
            e(r),
            inner(r)
        ),
        16 => format!("return {};", e(r)),
        _ => {
            let k = r.below(3);
            let arms: Vec<String> = (0..=k).map(|_| arm(r, d.min(1))).collect();
            format!("match {} {{ {} }}", e(r), arms.join(""))
        }
    }
}

fn item(r: &mut R) -> String {
    let c = comment(r);
    let g = if r.pct(20) {
        r.pick(&["<T>", "<T: Ord + Clone, U,>", "<>"])
    } else {
        ""
    };
    let p = if r.pct(10) { "pub " } else { "" };
    match r.below(9) {
        0 => format!(
            "{c}{p}const {}: {} = {};\n",
            r.pick(NAMES),
            ty(r),
            expr(r, 2)
        ),
        1 => format!(
            "{c}{p}struct {}{g} {{ {}pub a: {}, {}b: {} {}}}\n",
            r.pick(NAMES),
            comment(r),
            ty(r),
            comment(r),
            ty(r),
            comment(r)
        ),
        2 => format!(
            "{c}enum {}{g} {{ {}A, {}B({}, {},), C() {}}}\n",
            r.pick(NAMES),
            comment(r),
            comment(r),
            ty(r),
            ty(r),
            comment(r)
        ),
        _ => {
            let ps: Vec<String> = (0..r.below(4))
                .map(|i| format!("p{i}: {}", ty(r)))
                .collect();
            let ret = if r.pct(50) {
                format!(" -> {}", ty(r))
            } else {
                String::new()
            };
            let uses = if r.pct(30) {
                r.pick(&[" uses io", " uses io, net"])
            } else {
                ""
            };
            let mut b = String::new();
            for _ in 0..r.below(4) {
                b.push_str(&comment(r));
                b.push_str(&stmt(r, 2));
                b.push('\n');
            }
            if r.pct(40) {
                b.push_str(&tail(r, 2));
            }
            b.push_str(&comment(r));
            format!(
                "{c}{p}fn {}{g}({}){ret}{uses} {{ {b} }}\n",
                r.pick(NAMES),
                ps.join(", ")
            )
        }
    }
}

fn difference(a: &Node, b: &Node) -> String {
    let same = a.kind == b.kind
        && a.val == b.val
        && a.kids.len() == b.kids.len()
        && a.comments == b.comments
        && a.end_comments == b.end_comments;
    match a.kids.iter().zip(&b.kids).find(|(x, y)| !x.same_tree(y)) {
        Some((x, y)) if same => difference(x, y),
        _ => format!(
            "{:?} {:?} {:?} {:?} kids {}\n   vs {:?} {:?} {:?} {:?} kids {}",
            a.kind,
            a.val,
            a.comments,
            a.end_comments,
            a.kids.len(),
            b.kind,
            b.val,
            b.comments,
            b.end_comments,
            b.kids.len()
        ),
    }
}

fn wrong(src: &str) -> Option<String> {
    let p = parse_file(src, 0).ok()?;
    let out = print_file(&p.items, &p.end_comments);
    let q = match parse_file(&out, 0) {
        Ok(q) => q,
        Err(e) => {
            return Some(format!(
                "does not read back: {} {}\n{src}\n=>\n{out}",
                e.code, e.msg
            ))
        }
    };
    let same =
        p.items.len() == q.items.len() && p.items.iter().zip(&q.items).all(|(a, b)| a.same_tree(b));
    if !same {
        let what = difference(&p.items[0], &q.items[0]);
        return Some(format!("another tree: {what}\n{src}\n=>\n{out}"));
    }
    let again = print_file(&q.items, &q.end_comments);
    (again != out).then(|| format!("not stable\n{src}\n=>\n{out}\n=>\n{again}"))
}

#[test]
fn what_the_parser_accepts_is_printed_so_that_it_reads_the_same() {
    let cases = common::setting("GRAFT_GRAMMAR_CASES", 10_000);
    let first = common::first_seed();
    let bad = common::on_big_stack(move || {
        (first + 1..=first + cases)
            .filter_map(|case| wrong(&item(&mut R(case.wrapping_mul(0x9E37_79B9_7F4A_7C15)))))
            .min_by_key(String::len)
    });
    assert_eq!(bad, None, "{}", bad.as_deref().unwrap_or(""));
}

/// How strongly an operator binds, as it is in Rust, except that Rust wants parentheses for
/// two comparisons in a row. The compiler and the interpreter share
/// one parser, so running programs would not show a mistake in it.
fn strength(op: &str) -> usize {
    let from_weak_to_strong: [&[&str]; 10] = [
        &["||"],
        &["&&"],
        &["==", "!="],
        &["<", "<=", ">", ">="],
        &["|"],
        &["^"],
        &["&"],
        &["<<", ">>"],
        &["+", "-"],
        &["*", "/", "%"],
    ];
    let at = from_weak_to_strong.iter().position(|ops| ops.contains(&op));
    at.expect("an operator")
}

#[test]
fn operators_bind_as_strongly_as_in_rust() {
    let ops = "|| && == != < <= > >= | ^ & << >> + - * / %";
    let tree = |e: &str| {
        let src = format!("fn f() {{\n    let x = {e};\n}}\n");
        common::project_from(&src).map(|p| p.items)
    };
    for first in ops.split(' ') {
        for second in ops.split(' ') {
            let bare = tree(&format!("a {first} b {second} c"));
            let bare = bare.unwrap_or_else(|d| panic!("{first} {second}: {}", d.message));
            let clear = match strength(first) >= strength(second) {
                true => format!("(a {first} b) {second} c"),
                false => format!("a {first} (b {second} c)"),
            };
            let clear = tree(&clear).unwrap_or_else(|d| panic!("{first} {second}: {}", d.message));
            assert!(bare[0].same_tree(&clear[0]), "a {first} b {second} c");
        }
        let cast = tree(&format!("a {first} -b as f64")).expect("parses");
        let clear = tree(&format!("a {first} to_f64(-b)")).expect("parses");
        assert!(cast[0].same_tree(&clear[0]), "a {first} -b as f64");
        let unary = tree(&format!("-a {first} !b")).expect("parses");
        let clear = tree(&format!("(-a) {first} (!b)")).expect("parses");
        assert!(unary[0].same_tree(&clear[0]), "-a {first} !b");
    }
}
