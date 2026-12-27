//! Random well-typed, terminating programs for differential testing. Functions
//! only call lower-numbered functions and every loop is a bounded counter loop,
//! so nothing recurses or runs forever. Edge-value literals and divisors are
//! over-represented on purpose: they are where code generators go wrong.
//! Arrays (`i64` and `bool`), borrowed slices and text appear too, with the
//! occasional out-of-range index to exercise the bounds trap. So do owned vecs:
//! the generator tracks which ones it has moved, so every program obeys the
//! ownership rules, and `main` prints the heap's live count after each call,
//! which must be zero because every function frees what it allocated.
#![allow(dead_code)]

use std::collections::HashSet;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng((seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub fn pct(&mut self, p: usize) -> bool {
        self.below(100) < p
    }

    fn pick(&mut self, xs: &[&'static str]) -> &'static str {
        xs[self.below(xs.len())]
    }
}

const LITERALS: [&str; 26] = [
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "7",
    "8",
    "10",
    "13",
    "100",
    "255",
    "1000",
    "65536",
    "2147483647",
    "2147483648",
    "4294967296",
    "9223372036854775807",
    "(-1)",
    "(-2)",
    "(-7)",
    "(-100)",
    "(-2147483648)",
    "(-2147483649)",
    "(-9223372036854775808)",
    "(-9223372036854775807)",
];

const DIVISORS: [&str; 14] = [
    "1",
    "2",
    "3",
    "5",
    "7",
    "10",
    "16",
    "100",
    "(-1)",
    "(-3)",
    "9223372036854775807",
    "4294967296",
    "(-2147483648)",
    "1000000007",
];

/// Library functions every generated program starts with; the random code calls
/// them to exercise borrowed slices and text parameters.
const HELPERS: &str = "\
fn sum_arr(a: &[i64]) -> i64 {
    let mut total = 0;
    let mut i = 0;
    while i < len(a) {
        total = total * 3 + a[i];
        i = i + 1;
    }
    return total;
}

fn fill_arr(a: &mut [i64], v: i64) {
    let mut i = 0;
    while i < len(a) {
        a[i] = v + i;
        i = i + 1;
    }
}

fn rev_arr(a: &mut [i64]) {
    let mut i = 0;
    let mut j = len(a) - 1;
    while i < j {
        let t = a[i];
        a[i] = a[j];
        a[j] = t;
        i = i + 1;
        j = j - 1;
    }
}

fn at(a: &[i64], i: i64) -> i64 {
    return a[i];
}

fn tlen(t: text) -> i64 {
    return len(t);
}

fn mk_vec(k: i64) -> vec {
    let mut v = vec_new();
    let mut i = 0;
    while i < k {
        v = vec_push(v, i * 7 + 1);
        i = i + 1;
    }
    return v;
}

fn grow(v: vec, x: i64) -> vec {
    let mut w = v;
    w = vec_push(w, x);
    return w;
}

fn eat_vec(v: vec) -> i64 {
    return sum_arr(&v) + len(v);
}

fn show_vec(v: vec) uses io {
    print(sum_arr(&v));
}

fn slen(s: &string) -> i64 {
    return len(s);
}

fn sbyte(s: &string, i: i64) -> i64 {
    return byte_at(s, i);
}

fn mk_str(k: i64) -> string {
    let mut s = string_new();
    let mut i = 0;
    while i < k {
        s = string_push(s, 97 + i % 26);
        i = i + 1;
    }
    return s;
}

fn eat_str(s: string) -> i64 {
    if len(s) > 0 {
        return byte_at(s, 0) + slen(&s) * 1000;
    }
    return 0;
}

fn show_str(s: string) uses io {
    print_text(s);
    print_text(banner());
    print(len(s));
}

fn banner() -> text {
    return \"== graft ==\\n\";
}

struct Pt {
    x: i64,
    y: i64,
}

struct Seg {
    a: Pt,
    b: Pt,
    on: bool,
    tag: text,
}

fn mk_pt(x: i64, y: i64) -> Pt {
    return Pt { x: x, y: y };
}

fn swap_pt(p: Pt) -> Pt {
    return Pt { x: p.y, y: p.x };
}

fn add_pt(p: Pt, q: Pt) -> Pt {
    return Pt { x: p.x + q.x, y: p.y + q.y };
}

fn len2(p: Pt) -> i64 {
    return p.x * p.x + p.y * p.y;
}

fn mk_seg(a: Pt, b: Pt) -> Seg {
    return Seg { a: a, b: b, on: len2(a) < len2(b), tag: \"seg\" };
}

fn flip(s: Seg) -> Seg {
    let mut t = s;
    t.on = !s.on;
    t.a = s.b;
    t.b = s.a;
    return t;
}

fn span(s: Seg) -> i64 {
    if s.on {
        return len2(s.b) - len2(s.a);
    }
    return len2(s.a) + 1;
}

fn tag_len(s: Seg) -> i64 {
    return len(s.tag);
}

";

/// Decoded text literals the generator draws from (no carriage returns: the
/// test harness normalises line endings of the program's output only).
const TEXTS: [&str; 9] = [
    "",
    "x",
    "hi",
    "a b\n",
    "tab\there",
    "quote \" and \\",
    "nul\0inside",
    "braces { } [ ] ;",
    "ünïcode ✓",
];

/// The source spelling of `text`, escaped the way the canonical printer does.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// An array in scope: `i64` elements, or `bool` when `boolean` is set.
struct ArrVar {
    name: String,
    len: usize,
    mutable: bool,
    boolean: bool,
}

/// A vec in scope. `min_len` is how many elements it had when it was declared;
/// it only ever grows, so an index below it is always in range.
struct VecVar {
    name: String,
    min_len: usize,
}

struct Var {
    name: String,
    assignable: bool,
    /// Loop counters must never be shadowed or assigned by random statements.
    shadowable: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Pt,
    Seg,
}

/// A struct local in scope.
#[derive(Clone)]
struct StructVar {
    name: String,
    shape: Shape,
    mutable: bool,
}

/// A small function made of one `return`, with no effects: the shape a release
/// build inlines.
struct Pure {
    name: String,
    arity: usize,
    boolean: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Tail {
    None,
    Maybe,
    Always,
}

struct Gen {
    rng: Rng,
    scopes: Vec<Vec<Var>>,
    arrays: Vec<Vec<ArrVar>>,
    structs: Vec<Vec<StructVar>>,
    vecs: Vec<Vec<VecVar>>,
    /// Strings in scope, tracked like vecs.
    strs: Vec<Vec<VecVar>>,
    /// A vec or string the expression being built must not read: the statement
    /// around it moves that value first.
    hidden: Option<String>,
    next_id: usize,
    arities: Vec<usize>,
    /// The name of each function `arities` counts: `f` for a plain one, `r` for one
    /// that returns a call of itself.
    names: Vec<String>,
    pures: Vec<Pure>,
    /// Only functions declared `-> i64` may contain `return value;`.
    returns_value: bool,
}

pub fn program(seed: u64) -> String {
    let mut g = Gen {
        rng: Rng::new(seed),
        scopes: Vec::new(),
        arrays: Vec::new(),
        structs: Vec::new(),
        vecs: Vec::new(),
        strs: Vec::new(),
        hidden: None,
        next_id: 0,
        arities: Vec::new(),
        names: Vec::new(),
        pures: Vec::new(),
        returns_value: true,
    };
    let mut out = String::from(HELPERS);
    for _ in 0..g.rng.below(5) {
        out += &g.pure_helper();
    }
    let nf = 1 + g.rng.below(4);
    for i in 0..nf {
        let arity = g.rng.below(6);
        g.arrays = vec![Vec::new()];
        g.structs = vec![Vec::new()];
        g.vecs = vec![Vec::new()];
        g.strs = vec![Vec::new()];
        g.scopes = vec![(0..arity)
            .map(|k| Var {
                name: format!("p{k}"),
                assignable: false,
                shadowable: true,
            })
            .collect()];
        let params: Vec<String> = (0..arity).map(|k| format!("p{k}: i64")).collect();
        let recursive = arity >= 1 && g.rng.pct(25);
        let name = format!("{}{i}", if recursive { "r" } else { "f" });
        let body = if recursive {
            g.tail_body(&name, arity)
        } else {
            let count = 2 + g.rng.below(6);
            g.body(2, count, Tail::Always)
        };
        out += &format!(
            "fn {name}({}) -> i64 uses io {{\n{body}\n}}\n\n",
            params.join(", ")
        );
        g.arities.push(arity);
        g.names.push(name);
    }
    g.scopes = vec![Vec::new()];
    g.arrays = vec![Vec::new()];
    g.structs = vec![Vec::new()];
    g.vecs = vec![Vec::new()];
    g.strs = vec![Vec::new()];
    g.returns_value = false;
    let mut calls = Vec::new();
    for j in 0..nf {
        let args: Vec<String> = (0..g.arities[j]).map(|_| g.literal()).collect();
        calls.push(format!(
            "print({}({}));\nprint(heap_live());",
            g.names[j],
            args.join(", ")
        ));
    }
    let count = 2 + g.rng.below(5);
    let body = g.body(2, count, Tail::None);
    out += &format!("fn main() uses io {{\n{}\n{body}\n}}\n", calls.join("\n"));
    out
}

impl Gen {
    fn fresh(&mut self, prefix: &str) -> String {
        self.next_id += 1;
        format!("{prefix}{}", self.next_id)
    }

    fn literal(&mut self) -> String {
        if self.rng.pct(25) {
            self.rng.below(60).to_string()
        } else {
            self.rng.pick(&LITERALS).to_string()
        }
    }

    fn var(&mut self) -> Option<String> {
        let all: Vec<&Var> = self.scopes.iter().flatten().collect();
        if all.is_empty() {
            None
        } else {
            Some(all[self.rng.below(all.len())].name.clone())
        }
    }

    fn leaf(&mut self) -> String {
        if self.rng.pct(55) {
            if let Some(v) = self.var() {
                return v;
            }
        }
        self.literal()
    }

    fn int(&mut self, d: u32) -> String {
        let r = self.rng.below(100);
        if d == 0 || r < 20 {
            return self.leaf();
        }
        match r {
            20..=34 => self.leaf(),
            35..=39 => format!("(-{})", self.int(d - 1)),
            40..=84 => self.binary(d),
            85..=91 => self.array_value(),
            92..=96 => self.struct_int(d),
            _ => self.call(d),
        }
    }

    fn binary(&mut self, d: u32) -> String {
        let op = self.rng.pick(&["+", "+", "-", "-", "*", "*", "/", "%"]);
        let lhs = self.int(d - 1);
        let rhs = if (op == "/" || op == "%") && self.rng.pct(88) {
            self.rng.pick(&DIVISORS).to_string()
        } else {
            self.int(d - 1)
        };
        format!("({lhs} {op} {rhs})")
    }

    fn call(&mut self, d: u32) -> String {
        if self.arities.is_empty() || self.rng.pct(45) {
            if let Some(call) = self.pure_call_with(false, |g| g.int(d - 1)) {
                return call;
            }
        }
        if self.arities.is_empty() {
            return self.leaf();
        }
        let j = self.rng.below(self.arities.len());
        let args: Vec<String> = (0..self.arities[j]).map(|_| self.int(d - 1)).collect();
        format!("{}({})", self.names[j], args.join(", "))
    }

    /// A call of one of the pure helpers that return a `bool` (or an `i64`), with
    /// its arguments made by `arg`.
    fn pure_call_with(
        &mut self,
        boolean: bool,
        mut arg: impl FnMut(&mut Gen) -> String,
    ) -> Option<String> {
        let all: Vec<(String, usize)> = self
            .pures
            .iter()
            .filter(|p| p.boolean == boolean)
            .map(|p| (p.name.clone(), p.arity))
            .collect();
        if all.is_empty() {
            return None;
        }
        let (name, arity) = all[self.rng.below(all.len())].clone();
        let args: Vec<String> = (0..arity).map(|_| arg(self)).collect();
        Some(format!("{name}({})", args.join(", ")))
    }

    /// A function that counts one parameter down to zero by returning a call of
    /// itself, with the other arguments made of whatever the parameters hold. The
    /// counter is cut off at 40 so no run is deep.
    fn tail_body(&mut self, name: &str, arity: usize) -> String {
        let counter = self.rng.below(arity);
        let base = self.int(2);
        let args: Vec<String> = (0..arity)
            .map(|k| {
                if k == counter {
                    format!("(p{k} - 1)")
                } else {
                    self.int(2)
                }
            })
            .collect();
        let note = if self.rng.pct(40) {
            format!("print({});\n", self.int(2))
        } else {
            String::new()
        };
        format!(
            "if p{counter} <= 0 || p{counter} > 40 {{\nreturn {base};\n}}\n{note}return {name}({});",
            args.join(", ")
        )
    }

    fn pure_helper(&mut self) -> String {
        let arity = self.rng.below(4);
        let boolean = self.rng.pct(30);
        let i = self.pures.len();
        let name = format!("{}{i}", if boolean { "hb" } else { "h" });
        let params: Vec<String> = (0..arity).map(|k| format!("p{k}: i64")).collect();
        let (ret, expr) = if boolean {
            ("bool", self.pure_bool(arity, 3))
        } else {
            ("i64", self.pure_int(arity, 3))
        };
        self.pures.push(Pure {
            name: name.clone(),
            arity,
            boolean,
        });
        format!(
            "fn {name}({}) -> {ret} {{\nreturn {expr};\n}}\n\n",
            params.join(", ")
        )
    }

    fn pure_leaf(&mut self, arity: usize) -> String {
        if arity > 0 && self.rng.pct(65) {
            format!("p{}", self.rng.below(arity))
        } else {
            self.literal()
        }
    }

    fn pure_int(&mut self, arity: usize, d: u32) -> String {
        let r = self.rng.below(100);
        if d == 0 || r < 25 {
            return self.pure_leaf(arity);
        }
        match r {
            25..=34 => format!("(-{})", self.pure_int(arity, d - 1)),
            35..=84 => {
                let op = self.rng.pick(&["+", "+", "-", "-", "*", "*", "/", "%"]);
                let lhs = self.pure_int(arity, d - 1);
                let rhs = if (op == "/" || op == "%") && self.rng.pct(70) {
                    self.rng.pick(&DIVISORS).to_string()
                } else {
                    self.pure_int(arity, d - 1)
                };
                format!("({lhs} {op} {rhs})")
            }
            _ => self
                .pure_call_with(false, |g| g.pure_int(arity, d - 1))
                .unwrap_or_else(|| self.pure_leaf(arity)),
        }
    }

    fn pure_compare(&mut self, arity: usize, d: u32) -> String {
        let op = self.rng.pick(&["==", "!=", "<", "<=", ">", ">="]);
        let l = self.pure_int(arity, d.saturating_sub(1));
        let r = self.pure_int(arity, d.saturating_sub(1));
        format!("({l} {op} {r})")
    }

    fn pure_bool(&mut self, arity: usize, d: u32) -> String {
        let r = self.rng.below(100);
        if d == 0 || r < 45 {
            return self.pure_compare(arity, d);
        }
        match r {
            45..=69 => {
                let op = self.rng.pick(&["&&", "||"]);
                let l = self.pure_bool(arity, d - 1);
                let r = self.pure_bool(arity, d - 1);
                format!("({l} {op} {r})")
            }
            70..=79 => format!("(!{})", self.pure_bool(arity, d - 1)),
            80..=89 => self.rng.pick(&["true", "false"]).to_string(),
            _ => self
                .pure_call_with(true, |g| g.pure_int(arity, d - 1))
                .unwrap_or_else(|| self.pure_compare(arity, d)),
        }
    }

    fn compare(&mut self, d: u32) -> String {
        let op = self.rng.pick(&["==", "!=", "<", "<=", ">", ">="]);
        let l = self.int(d.saturating_sub(1));
        let r = self.int(d.saturating_sub(1));
        format!("({l} {op} {r})")
    }

    fn boolean(&mut self, d: u32) -> String {
        if d > 0 && self.rng.pct(8) {
            if let Some(call) = self.pure_call_with(true, |g| g.int(d - 1)) {
                return call;
            }
        }
        let r = self.rng.below(100);
        if d == 0 || r < 55 {
            return self.compare(d);
        }
        match r {
            55..=74 => {
                let op = self.rng.pick(&["&&", "||"]);
                let l = self.boolean(d - 1);
                let r = self.boolean(d - 1);
                format!("({l} {op} {r})")
            }
            75..=84 => format!("(!{})", self.boolean(d - 1)),
            85..=92 => self.rng.pick(&["true", "false"]).to_string(),
            93..=95 => self.bool_element().unwrap_or_else(|| self.compare(d)),
            96..=98 => self.seg_flag().unwrap_or_else(|| self.compare(d)),
            _ => self.compare(d),
        }
    }

    /// Statements of one block; optionally ends with a `return`.
    fn body(&mut self, depth: u32, count: usize, tail: Tail) -> String {
        self.scopes.push(Vec::new());
        self.arrays.push(Vec::new());
        self.structs.push(Vec::new());
        self.vecs.push(Vec::new());
        self.strs.push(Vec::new());
        let mut lines: Vec<String> = (0..count).map(|_| self.stmt(depth)).collect();
        if tail == Tail::Always || (tail == Tail::Maybe && self.returns_value && self.rng.pct(15)) {
            lines.push(format!("return {};", self.int(3)));
        }
        self.scopes.pop();
        self.arrays.pop();
        self.structs.pop();
        self.vecs.pop();
        self.strs.pop();
        lines.join("\n")
    }

    fn stmt(&mut self, depth: u32) -> String {
        match self.rng.below(100) {
            0..=17 => self.let_stmt(),
            18..=33 => match self.assign() {
                Some(s) => s,
                None => self.let_stmt(),
            },
            34..=42 => self.array_stmt(),
            43..=46 => self.text_stmt(),
            47..=57 => self.struct_stmt(),
            58..=67 => self.vec_stmt(depth),
            68..=75 => self.str_stmt(depth),
            76..=87 if depth > 0 => self.if_stmt(depth),
            88..=99 if depth > 0 => self.while_stmt(depth),
            _ => format!("print({});", self.int(3)),
        }
    }

    /// Struct locals that can be named now: the innermost declaration of a name wins.
    fn structs_in_scope(&self) -> Vec<StructVar> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for scope in self.structs.iter().rev() {
            for v in scope.iter().rev() {
                if seen.insert(v.name.clone()) {
                    out.push(v.clone());
                }
            }
        }
        out
    }

    fn pick_struct(&mut self, shape: Shape) -> Option<StructVar> {
        let all: Vec<StructVar> = self
            .structs_in_scope()
            .into_iter()
            .filter(|v| v.shape == shape)
            .collect();
        (!all.is_empty()).then(|| all[self.rng.below(all.len())].clone())
    }

    /// A `Pt` that needs no call: a variable, a field of a `Seg`, or a literal.
    fn pt_value(&mut self, d: u32) -> String {
        let d = d.saturating_sub(1);
        match self.rng.below(100) {
            0..=39 => match self.pick_struct(Shape::Pt) {
                Some(v) => v.name,
                None => self.pt_literal(d),
            },
            40..=59 => match self.pick_struct(Shape::Seg) {
                Some(v) => format!("{}.{}", v.name, if self.rng.pct(50) { "a" } else { "b" }),
                None => self.pt_literal(d),
            },
            _ => self.pt_literal(d),
        }
    }

    fn pt_literal(&mut self, d: u32) -> String {
        let x = self.int(d);
        let y = self.int(d);
        format!("Pt {{ x: {x}, y: {y} }}")
    }

    /// A `Pt` for a `let` or an assignment, where a struct-returning call may stand.
    fn pt_any(&mut self, d: u32) -> String {
        match self.rng.below(100) {
            0..=44 => self.pt_value(d),
            45..=59 => {
                let (x, y) = (self.int(d.saturating_sub(1)), self.int(d.saturating_sub(1)));
                format!("mk_pt({x}, {y})")
            }
            60..=79 => format!("swap_pt({})", self.pt_value(d)),
            _ => format!("add_pt({}, {})", self.pt_value(d), self.pt_value(d)),
        }
    }

    /// A `Seg` that needs no call: a variable or a literal.
    fn seg_value(&mut self, d: u32) -> String {
        if self.rng.pct(45) {
            if let Some(v) = self.pick_struct(Shape::Seg) {
                return v.name;
            }
        }
        let (a, b) = (self.pt_value(d), self.pt_value(d));
        let on = self.boolean(d.saturating_sub(1).min(1));
        let tag = quoted(TEXTS[self.rng.below(TEXTS.len())]);
        format!("Seg {{ a: {a}, b: {b}, on: {on}, tag: {tag} }}")
    }

    fn seg_any(&mut self, d: u32) -> String {
        match self.rng.below(100) {
            0..=49 => self.seg_value(d),
            50..=74 => format!("mk_seg({}, {})", self.pt_value(d), self.pt_value(d)),
            _ => format!("flip({})", self.seg_value(d)),
        }
    }

    /// An `i64` computed from structs.
    fn struct_int(&mut self, d: u32) -> String {
        let d = d.saturating_sub(1);
        match self.rng.below(100) {
            0..=34 => {
                if let Some(v) = self.pick_struct(Shape::Pt) {
                    return format!("{}.{}", v.name, if self.rng.pct(50) { "x" } else { "y" });
                }
                format!("len2({})", self.pt_value(d))
            }
            35..=54 => match self.pick_struct(Shape::Seg) {
                Some(v) => {
                    let side = if self.rng.pct(50) { "a" } else { "b" };
                    let coord = if self.rng.pct(50) { "x" } else { "y" };
                    format!("{}.{side}.{coord}", v.name)
                }
                None => format!("len2({})", self.pt_value(d)),
            },
            55..=79 => format!("len2({})", self.pt_value(d)),
            80..=92 => format!("span({})", self.seg_value(d)),
            _ => format!("tag_len({})", self.seg_value(d)),
        }
    }

    /// The `on` flag of a `Seg` in scope.
    fn seg_flag(&mut self) -> Option<String> {
        self.pick_struct(Shape::Seg)
            .map(|v| format!("{}.on", v.name))
    }

    fn declare_struct(&mut self) -> String {
        let seg = self.rng.pct(40);
        let mutable = self.rng.pct(70);
        let init = if seg { self.seg_any(2) } else { self.pt_any(2) };
        let name = self.fresh(if seg { "g" } else { "s" });
        self.structs.last_mut().expect("scope").push(StructVar {
            name: name.clone(),
            shape: if seg { Shape::Seg } else { Shape::Pt },
            mutable,
        });
        format!("let {}{name} = {init};", if mutable { "mut " } else { "" })
    }

    fn struct_stmt(&mut self) -> String {
        let all = self.structs_in_scope();
        if all.is_empty() || (all.len() < 5 && self.rng.pct(30)) {
            return self.declare_struct();
        }
        let v = all[self.rng.below(all.len())].clone();
        let n = &v.name;
        let coord = if self.rng.pct(50) { "x" } else { "y" };
        match v.shape {
            Shape::Pt => match self.rng.below(100) {
                0..=19 if v.mutable => format!("{n}.{coord} = {};", self.int(2)),
                20..=34 if v.mutable => format!("{n} = {};", self.pt_any(2)),
                35..=44 if v.mutable => format!("{n} = Pt {{ x: {n}.y, y: {n}.x }};"),
                45..=54 => format!("print({n}.{coord});"),
                55..=64 => format!("print(len2({n}));"),
                65..=74 => {
                    // Shadows itself: the new value is computed from the old one.
                    self.structs.last_mut().expect("scope").push(StructVar {
                        name: n.clone(),
                        shape: Shape::Pt,
                        mutable: false,
                    });
                    format!("let {n} = Pt {{ x: {n}.y + 1, y: {n}.x }};")
                }
                _ => self.declare_struct(),
            },
            Shape::Seg => match self.rng.below(100) {
                0..=11 if v.mutable => format!("{n}.a.{coord} = {};", self.int(2)),
                12..=21 if v.mutable => {
                    let side = if self.rng.pct(50) { "a" } else { "b" };
                    format!("{n}.{side} = {};", self.pt_any(2))
                }
                22..=29 if v.mutable => format!("{n}.on = {};", self.boolean(1)),
                30..=35 if v.mutable => format!("{n} = {};", self.seg_any(2)),
                36..=41 if v.mutable => format!("{n}.a = {n}.b;"),
                42..=46 if v.mutable => {
                    format!("{n} = Seg {{ a: {n}.b, b: {n}.a, on: !{n}.on, tag: {n}.tag }};")
                }
                47..=50 if v.mutable => {
                    format!("{n}.tag = {};", quoted(TEXTS[self.rng.below(TEXTS.len())]))
                }
                51..=60 => format!("print(span({n}));"),
                61..=68 => format!("print_text({n}.tag);"),
                69..=74 => format!("print(tag_len({n}));"),
                75..=84 => format!("if {n}.on {{ print(1); }} else {{ print(0); }}"),
                _ => self.declare_struct(),
            },
        }
    }

    fn arrays_in_scope(&self) -> Vec<&ArrVar> {
        self.arrays.iter().flatten().collect()
    }

    /// An index into an array of `len`: almost always valid, sometimes just
    /// outside it so the bounds trap gets exercised too.
    fn index(&mut self, len: usize) -> String {
        match self.rng.below(100) {
            0..=1 => len.to_string(),
            2..=3 => "(-1)".to_string(),
            4..=5 => self.int(1),
            6..=14 => (len - 1).to_string(),
            _ => self.rng.below(len).to_string(),
        }
    }

    /// An `i64` read from an array in scope, or a call that borrows one.
    fn array_value(&mut self) -> String {
        if self.rng.pct(25) {
            if let Some(read) = self.str_value() {
                return read;
            }
        }
        let mut ints: Vec<(String, usize)> = self
            .arrays_in_scope()
            .into_iter()
            .filter(|a| !a.boolean)
            .map(|a| (a.name.clone(), a.len))
            .collect();
        ints.extend(self.vecs_in_scope());
        if ints.is_empty() {
            return self.leaf();
        }
        let (name, len) = ints[self.rng.below(ints.len())].clone();
        match self.rng.below(100) {
            0..=59 => format!("{name}[{}]", self.index(len)),
            60..=74 => format!("at(&{name}, {})", self.index(len)),
            75..=89 => format!("sum_arr(&{name})"),
            _ => format!("len({name})"),
        }
    }

    fn bool_element(&mut self) -> Option<String> {
        let bools: Vec<(String, usize)> = self
            .arrays_in_scope()
            .into_iter()
            .filter(|a| a.boolean)
            .map(|a| (a.name.clone(), a.len))
            .collect();
        if bools.is_empty() {
            return None;
        }
        let (name, len) = bools[self.rng.below(bools.len())].clone();
        Some(format!("{name}[{}]", self.index(len)))
    }

    fn declare_array(&mut self) -> String {
        let name = self.fresh("a");
        let boolean = self.rng.pct(30);
        let mutable = self.rng.pct(80);
        let len = *[1usize, 2, 3, 5, 8, 9, 16, 33]
            .get(self.rng.below(8))
            .unwrap_or(&3);
        let element = |g: &mut Gen| if boolean { g.boolean(1) } else { g.int(2) };
        let init = if self.rng.pct(50) {
            let n = len.min(6);
            let items: Vec<String> = (0..n).map(|_| element(self)).collect();
            self.arrays.last_mut().expect("scope").push(ArrVar {
                name: name.clone(),
                len: n,
                mutable,
                boolean,
            });
            format!("[{}]", items.join(", "))
        } else {
            let value = element(self);
            self.arrays.last_mut().expect("scope").push(ArrVar {
                name: name.clone(),
                len,
                mutable,
                boolean,
            });
            format!("[{value}; {len}]")
        };
        format!("let {}{name} = {init};", if mutable { "mut " } else { "" })
    }

    fn array_stmt(&mut self) -> String {
        let all: Vec<(String, usize, bool, bool)> = self
            .arrays_in_scope()
            .into_iter()
            .map(|a| (a.name.clone(), a.len, a.mutable, a.boolean))
            .collect();
        if all.is_empty() || (all.len() < 4 && self.rng.pct(35)) {
            return self.declare_array();
        }
        let (name, len, mutable, boolean) = all[self.rng.below(all.len())].clone();
        match self.rng.below(100) {
            0..=39 if mutable => {
                let value = if boolean {
                    self.boolean(1)
                } else {
                    self.int(2)
                };
                format!("{name}[{}] = {value};", self.index(len))
            }
            40..=54 if mutable && !boolean => {
                if self.rng.pct(50) {
                    format!("fill_arr(&mut {name}, {});", self.int(1))
                } else {
                    format!("rev_arr(&mut {name});")
                }
            }
            55..=64 if !boolean => format!("print(sum_arr(&{name}));"),
            65..=74 => format!("print(len({name}));"),
            _ if boolean => format!(
                "if {name}[{}] {{ print(1); }} else {{ print(0); }}",
                self.index(len)
            ),
            _ => format!("print({name}[{}]);", self.index(len)),
        }
    }

    fn vecs_in_scope(&self) -> Vec<(String, usize)> {
        self.vecs
            .iter()
            .flatten()
            .filter(|v| self.hidden.as_deref() != Some(v.name.as_str()))
            .map(|v| (v.name.clone(), v.min_len))
            .collect()
    }

    /// Builds an expression that must not read `name`.
    fn hiding(&mut self, name: &str, make: impl FnOnce(&mut Gen) -> String) -> String {
        let before = self.hidden.replace(name.to_string());
        let out = make(self);
        self.hidden = before;
        out
    }

    /// A vec of the current block, moved away: nothing may name it afterwards.
    fn forget_vec(&mut self, name: &str) {
        for scopes in [&mut self.vecs, &mut self.strs] {
            if let Some(scope) = scopes.last_mut() {
                scope.retain(|v| v.name != name);
            }
        }
    }

    fn remember_vec(&mut self, name: &str, min_len: usize) {
        self.vecs.last_mut().expect("scope").push(VecVar {
            name: name.to_string(),
            min_len,
        });
    }

    fn declare_vec(&mut self) -> String {
        let name = self.fresh("w");
        match self.rng.below(100) {
            0..=34 => {
                let k = 1 + self.rng.below(6);
                self.remember_vec(&name, k);
                format!("let mut {name} = mk_vec({k});")
            }
            35..=64 => {
                let n = 1 + self.rng.below(4);
                let mut lines = vec![format!("let mut {name} = vec_new();")];
                for _ in 0..n {
                    lines.push(format!("{name} = vec_push({name}, {});", self.int(2)));
                }
                self.remember_vec(&name, n);
                lines.join("\n")
            }
            65..=79 => {
                let first = self.int(2);
                self.remember_vec(&name, 1);
                format!("let mut {name} = vec_push(vec_new(), {first});")
            }
            _ => {
                let here: Vec<(String, usize)> = self
                    .vecs
                    .last()
                    .map(|s| s.iter().map(|v| (v.name.clone(), v.min_len)).collect())
                    .unwrap_or_default();
                let Some((from, len)) = here.first().cloned() else {
                    self.remember_vec(&name, 2);
                    return format!("let mut {name} = mk_vec(2);");
                };
                let value = self.hiding(&from, |g| g.int(2));
                self.forget_vec(&from);
                self.remember_vec(&name, len + 1);
                format!("let mut {name} = grow({from}, {value});")
            }
        }
    }

    fn vec_stmt(&mut self, depth: u32) -> String {
        let all = self.vecs_in_scope();
        if all.is_empty() || (all.len() < 4 && self.rng.pct(30)) {
            let declared = self.declare_vec();
            // Most vecs are made to be used: follow the declaration with an operation.
            return if self.rng.pct(60) {
                format!("{declared}\n{}", self.vec_stmt(depth))
            } else {
                declared
            };
        }
        let (n, len) = all[self.rng.below(all.len())].clone();
        let here = self
            .vecs
            .last()
            .is_some_and(|s| s.iter().any(|v| v.name == n));
        match self.rng.below(100) {
            0..=12 => {
                let value = self.hiding(&n, |g| g.int(2));
                format!("{n} = vec_push({n}, {value});")
            }
            13..=20 => {
                let value = self.hiding(&n, |g| g.int(2));
                format!("{n} = grow({n}, {value});")
            }
            21..=33 => format!("{n}[{}] = {};", self.index(len), self.int(2)),
            34..=40 => {
                if self.rng.pct(50) {
                    format!("fill_arr(&mut {n}, {});", self.int(1))
                } else {
                    format!("rev_arr(&mut {n});")
                }
            }
            41..=46 => format!("print(sum_arr(&{n}));"),
            47..=50 => format!("print(len({n}));"),
            51..=55 => format!("print({n}[{}]);", self.index(len)),
            56..=60 => "print(heap_live());".to_string(),
            61..=72 if here => {
                self.forget_vec(&n);
                if self.rng.pct(40) {
                    format!("show_vec({n});")
                } else {
                    format!("print(eat_vec({n}));")
                }
            }
            73..=88 if here && depth > 0 => {
                let cond = self.boolean(2);
                self.forget_vec(&n);
                let then = self.branch(depth - 1);
                let other = self.branch(depth - 1);
                let (first, second) = if self.rng.pct(30) {
                    (format!("show_vec({n});"), format!("print(eat_vec({n}));"))
                } else {
                    (format!("print(eat_vec({n}));"), format!("show_vec({n});"))
                };
                format!("if {cond} {{\n{first}\n{then}\n}} else {{\n{second}\n{other}\n}}")
            }
            89..=94 => format!("print(eat_vec(mk_vec({})));", self.rng.below(7)),
            95..=99 => format!("print(eat_vec(grow(mk_vec(2), {})));", self.int(2)),
            _ => format!("print(sum_arr(&{n}));"),
        }
    }

    fn strs_in_scope(&self) -> Vec<(String, usize)> {
        self.strs
            .iter()
            .flatten()
            .filter(|v| self.hidden.as_deref() != Some(v.name.as_str()))
            .map(|v| (v.name.clone(), v.min_len))
            .collect()
    }

    /// A byte to push: mostly a letter or punctuation, sometimes a newline, and
    /// sometimes a value past 255 that only its low eight bits survive.
    fn byte_value(&mut self) -> String {
        match self.rng.below(100) {
            0..=59 => format!("(65 + ({} % 26))", self.int(1)),
            60..=69 => "10".to_string(),
            70..=79 => "321".to_string(),
            80..=84 => "(-191)".to_string(),
            _ => (32 + self.rng.below(90)).to_string(),
        }
    }

    /// A text literal that is not empty.
    fn nonempty_text(&mut self) -> &'static str {
        let t = TEXTS[1 + self.rng.below(TEXTS.len() - 1)];
        if t.is_empty() {
            "x"
        } else {
            t
        }
    }

    /// An `i64` read from a string in scope.
    fn str_value(&mut self) -> Option<String> {
        let all = self.strs_in_scope();
        if all.is_empty() {
            return None;
        }
        let (n, len) = all[self.rng.below(all.len())].clone();
        Some(match self.rng.below(100) {
            0..=29 => format!("len({n})"),
            30..=54 => format!("byte_at({n}, {})", self.index(len)),
            55..=74 => format!("slen(&{n})"),
            _ => format!("sbyte(&{n}, {})", self.index(len)),
        })
    }

    fn declare_str(&mut self) -> String {
        let name = self.fresh("q");
        match self.rng.below(100) {
            0..=29 => {
                let k = 1 + self.rng.below(6);
                self.strs.last_mut().expect("scope").push(VecVar {
                    name: name.clone(),
                    min_len: k,
                });
                format!("let mut {name} = mk_str({k});")
            }
            30..=54 => {
                let n = 1 + self.rng.below(4);
                let mut lines = vec![format!("let mut {name} = string_new();")];
                for _ in 0..n {
                    lines.push(format!(
                        "{name} = string_push({name}, {});",
                        self.byte_value()
                    ));
                }
                self.strs
                    .last_mut()
                    .expect("scope")
                    .push(VecVar { name, min_len: n });
                lines.join("\n")
            }
            55..=79 => {
                let text = self.nonempty_text();
                self.strs.last_mut().expect("scope").push(VecVar {
                    name: name.clone(),
                    min_len: text.len(),
                });
                format!("let mut {name} = string_from({});", quoted(text))
            }
            _ => {
                let here: Vec<(String, usize)> = self
                    .strs
                    .last()
                    .map(|s| s.iter().map(|v| (v.name.clone(), v.min_len)).collect())
                    .unwrap_or_default();
                let Some((from, len)) = here.first().cloned() else {
                    self.strs.last_mut().expect("scope").push(VecVar {
                        name: name.clone(),
                        min_len: 2,
                    });
                    return format!("let mut {name} = mk_str(2);");
                };
                let text = self.nonempty_text();
                self.forget_vec(&from);
                self.strs.last_mut().expect("scope").push(VecVar {
                    name: name.clone(),
                    min_len: len + text.len(),
                });
                format!("let mut {name} = string_append({from}, {});", quoted(text))
            }
        }
    }

    fn str_stmt(&mut self, depth: u32) -> String {
        let all = self.strs_in_scope();
        if all.is_empty() || (all.len() < 4 && self.rng.pct(30)) {
            let declared = self.declare_str();
            return if self.rng.pct(60) {
                format!("{declared}\n{}", self.str_stmt(depth))
            } else {
                declared
            };
        }
        let (n, len) = all[self.rng.below(all.len())].clone();
        let here = self
            .strs
            .last()
            .is_some_and(|s| s.iter().any(|v| v.name == n));
        match self.rng.below(100) {
            0..=17 => {
                let byte = self.hiding(&n, |g| g.byte_value());
                format!("{n} = string_push({n}, {byte});")
            }
            18..=29 => format!(
                "{n} = string_append({n}, {});",
                quoted(TEXTS[self.rng.below(TEXTS.len())])
            ),
            30..=37 => {
                let others: Vec<String> = all
                    .iter()
                    .map(|(m, _)| m.clone())
                    .filter(|m| *m != n)
                    .collect();
                if others.is_empty() {
                    format!("{n} = string_append({n}, banner());")
                } else {
                    let m = &others[self.rng.below(others.len())];
                    format!("{n} = string_append({n}, {m});")
                }
            }
            38..=45 => format!("{n} = string_append({n}, banner());"),
            46..=52 => format!("print_text({n});"),
            53..=58 => format!("print(len({n}));"),
            59..=66 => format!("print(byte_at({n}, {}));", self.index(len)),
            67..=71 => format!("print(slen(&{n}));"),
            72..=75 => format!("print(sbyte(&{n}, {}));", self.index(len)),
            76..=79 => "print(heap_live());".to_string(),
            80..=87 if here => {
                self.forget_vec(&n);
                if self.rng.pct(50) {
                    format!("show_str({n});")
                } else {
                    format!("print(eat_str({n}));")
                }
            }
            88..=94 if here && depth > 0 => {
                let cond = self.boolean(2);
                self.forget_vec(&n);
                let then = self.branch(depth - 1);
                let other = self.branch(depth - 1);
                format!(
                    "if {cond} {{\nshow_str({n});\n{then}\n}} else {{\nprint(eat_str({n}));\n{other}\n}}"
                )
            }
            95..=97 => format!("print(eat_str(mk_str({})));", self.rng.below(7)),
            _ => {
                let text = quoted(self.nonempty_text());
                format!("print(eat_str(string_from({text})));")
            }
        }
    }

    fn text_stmt(&mut self) -> String {
        let text = TEXTS[self.rng.below(TEXTS.len())];
        let literal = quoted(text);
        match self.rng.below(100) {
            0..=34 => format!("print_text({literal});"),
            35..=49 => format!("print(len({literal}));"),
            50..=59 => format!("print(tlen({literal}));"),
            60..=69 => "print_text(banner());".to_string(),
            _ if text.is_empty() => format!("print(len({literal}));"),
            _ => {
                let k = if self.rng.pct(95) {
                    self.rng.below(text.len())
                } else {
                    text.len() + self.rng.below(2)
                };
                format!("print(byte_at({literal}, {k}));")
            }
        }
    }

    fn let_stmt(&mut self) -> String {
        let mutable = self.rng.pct(65);
        let init = self.int(3);
        let name = self.let_name();
        self.scopes.last_mut().expect("scope").push(Var {
            name: name.clone(),
            assignable: mutable,
            shadowable: true,
        });
        format!(
            "let {}{name}: i64 = {init};",
            if mutable { "mut " } else { "" }
        )
    }

    /// Fresh name, or (sometimes) one from an outer scope to exercise shadowing.
    fn let_name(&mut self) -> String {
        if self.scopes.len() > 1 && self.rng.pct(20) {
            let (outer, current) = self.scopes.split_at(self.scopes.len() - 1);
            let names: Vec<&str> = outer
                .iter()
                .flatten()
                .filter(|v| v.shadowable)
                .map(|v| v.name.as_str())
                .filter(|n| !current[0].iter().any(|v| v.name == *n))
                .collect();
            if !names.is_empty() {
                return names[self.rng.below(names.len())].to_string();
            }
        }
        self.fresh("v")
    }

    fn assign(&mut self) -> Option<String> {
        let mut seen = HashSet::new();
        let mut names = Vec::new();
        for scope in self.scopes.iter().rev() {
            for v in scope.iter().rev() {
                if seen.insert(v.name.clone()) && v.assignable && v.shadowable {
                    names.push(v.name.clone());
                }
            }
        }
        if names.is_empty() {
            return None;
        }
        let name = names[self.rng.below(names.len())].clone();
        Some(format!("{name} = {};", self.int(3)))
    }

    fn branch(&mut self, depth: u32) -> String {
        let count = 1 + self.rng.below(3);
        self.body(depth, count, Tail::Maybe)
    }

    fn if_stmt(&mut self, depth: u32) -> String {
        let cond = self.boolean(2);
        let then = self.branch(depth - 1);
        let mut s = format!("if {cond} {{\n{then}\n}}");
        if self.rng.pct(30) {
            let cond = self.boolean(2);
            let block = self.branch(depth - 1);
            s += &format!(" else if {cond} {{\n{block}\n}}");
        }
        if self.rng.pct(50) {
            let block = self.branch(depth - 1);
            s += &format!(" else {{\n{block}\n}}");
        }
        s
    }

    fn while_stmt(&mut self, depth: u32) -> String {
        let counter = self.fresh("c");
        let limit = 1 + self.rng.below(5);
        self.scopes.last_mut().expect("scope").push(Var {
            name: counter.clone(),
            assignable: false,
            shadowable: false,
        });
        let count = 1 + self.rng.below(3);
        let inner = self.body(depth - 1, count, Tail::None);
        format!(
            "let mut {counter}: i64 = 0;\nwhile {counter} < {limit} {{\n{inner}\n{counter} = {counter} + 1;\n}}"
        )
    }
}
