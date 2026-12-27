//! Random well-typed, terminating programs for differential testing. Functions
//! only call lower-numbered functions and every loop is a bounded counter loop,
//! so nothing recurses or runs forever. Edge-value literals and divisors are
//! over-represented on purpose: they are where code generators go wrong.
//! Arrays (`i64` and `bool`), borrowed slices and text appear too, with the
//! occasional out-of-range index to exercise the bounds trap.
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

fn banner() -> text {
    return \"== graft ==\\n\";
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

struct Var {
    name: String,
    assignable: bool,
    /// Loop counters must never be shadowed or assigned by random statements.
    shadowable: bool,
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
    next_id: usize,
    arities: Vec<usize>,
    /// Only functions declared `-> i64` may contain `return value;`.
    returns_value: bool,
}

pub fn program(seed: u64) -> String {
    let mut g = Gen {
        rng: Rng::new(seed),
        scopes: Vec::new(),
        arrays: Vec::new(),
        next_id: 0,
        arities: Vec::new(),
        returns_value: true,
    };
    let nf = 1 + g.rng.below(4);
    let mut out = String::from(HELPERS);
    for i in 0..nf {
        let arity = g.rng.below(4);
        g.arrays = vec![Vec::new()];
        g.scopes = vec![(0..arity)
            .map(|k| Var {
                name: format!("p{k}"),
                assignable: false,
                shadowable: true,
            })
            .collect()];
        let params: Vec<String> = (0..arity).map(|k| format!("p{k}: i64")).collect();
        let count = 2 + g.rng.below(6);
        let body = g.body(2, count, Tail::Always);
        out += &format!(
            "fn f{i}({}) -> i64 uses io {{\n{body}\n}}\n\n",
            params.join(", ")
        );
        g.arities.push(arity);
    }
    g.scopes = vec![Vec::new()];
    g.arrays = vec![Vec::new()];
    g.returns_value = false;
    let mut calls = Vec::new();
    for j in 0..nf {
        let args: Vec<String> = (0..g.arities[j]).map(|_| g.literal()).collect();
        calls.push(format!("print(f{j}({}));", args.join(", ")));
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
        if self.arities.is_empty() {
            return self.leaf();
        }
        let j = self.rng.below(self.arities.len());
        let args: Vec<String> = (0..self.arities[j]).map(|_| self.int(d - 1)).collect();
        format!("f{j}({})", args.join(", "))
    }

    fn compare(&mut self, d: u32) -> String {
        let op = self.rng.pick(&["==", "!=", "<", "<=", ">", ">="]);
        let l = self.int(d.saturating_sub(1));
        let r = self.int(d.saturating_sub(1));
        format!("({l} {op} {r})")
    }

    fn boolean(&mut self, d: u32) -> String {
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
            93..=96 => self.bool_element().unwrap_or_else(|| self.compare(d)),
            _ => self.compare(d),
        }
    }

    /// Statements of one block; optionally ends with a `return`.
    fn body(&mut self, depth: u32, count: usize, tail: Tail) -> String {
        self.scopes.push(Vec::new());
        self.arrays.push(Vec::new());
        let mut lines: Vec<String> = (0..count).map(|_| self.stmt(depth)).collect();
        if tail == Tail::Always || (tail == Tail::Maybe && self.returns_value && self.rng.pct(15)) {
            lines.push(format!("return {};", self.int(3)));
        }
        self.scopes.pop();
        self.arrays.pop();
        lines.join("\n")
    }

    fn stmt(&mut self, depth: u32) -> String {
        match self.rng.below(100) {
            0..=24 => self.let_stmt(),
            25..=44 => match self.assign() {
                Some(s) => s,
                None => self.let_stmt(),
            },
            45..=56 => self.array_stmt(),
            57..=61 => self.text_stmt(),
            65..=84 if depth > 0 => self.if_stmt(depth),
            85..=99 if depth > 0 => self.while_stmt(depth),
            _ => format!("print({});", self.int(3)),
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
        let ints: Vec<(String, usize)> = self
            .arrays_in_scope()
            .into_iter()
            .filter(|a| !a.boolean)
            .map(|a| (a.name.clone(), a.len))
            .collect();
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
