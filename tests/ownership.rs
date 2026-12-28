//! Programs written without regard for ownership, of which the checker picks those it
//! accepts. What it accepts has to run like the reference interpreter says.
#![cfg(windows)]

mod common;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};

use common::random_program::Rng;
use common::{interp, on_big_stack, project_from, run_tier};

#[derive(Clone, Copy, PartialEq, Debug)]
enum T {
    Int,
    Str,
    P,
    S,
    E,
    N,
    K,
    VStr,
    VE,
    VP,
    VS,
    OStr,
    ON,
    OP,
    OE,
    R,
    M,
    MS,
    VV,
    OV,
    W,
    VW,
    OW,
    // In a generic function.
    G,
    VG,
    OG,
    BG,
}
use T::*;

const CONCRETE: [T; 23] = [
    Int, Str, P, S, E, N, K, VStr, VE, VP, VS, OStr, ON, OP, OE, R, M, MS, VV, OV, W, VW, OW,
];
const GENERIC: [T; 6] = [Int, Str, G, VG, OG, BG];

const HEAD: &str = r#"
struct P { x: i64, y: i64 }
struct S { a: string, b: string, v: vec<string>, n: i64, p: P }
enum E { A(string), B(string, i64), C(E, E), D(P), Z }
struct N { k: K, s: string }
enum K { Leaf(string), Num(i64), Sub(N), Opt(option<string>), Two(N, string) }
struct Bx<T> { item: T, more: vec<T> }
struct W { m: map<string, string>, a: string, n1: i64, n2: i64, n3: i64, n4: i64, o: option<N>, e: E, vp: vec<P> }
fn mk_W(n: i64) -> W { W { m: mk_M(n), a: mk_Str(n), n1: 1, n2: 2, n3: 3, n4: n, o: mk_ON(n), e: mk_E(n), vp: mk_VP(n) } }
fn mk_VW(n: i64) -> vec<W> { [mk_W(n), mk_W(n + 1)] }
fn mk_OW(n: i64) -> option<W> { if n % 3 == 0 { none } else { some(mk_W(n)) } }
fn mk_U(n: i64) -> result<unit, string> { if n % 2 == 0 { ok() } else { err(mk_Str(n)) } }
const CS: S = S { a: "ca", b: "cb", v: ["c1", "c2"], n: 3, p: P { x: 1, y: 2 } };
const CV: vec<string> = ["v1", "v2"];
fn mk_Int(n: i64) -> i64 { n }
fn mk_Str(n: i64) -> string { repeat("s", n % 5) + to_string(n) }
fn mk_P(n: i64) -> P { P { x: n, y: n + 1 } }
fn mk_S(n: i64) -> S { S { a: mk_Str(n), b: "lit", v: mk_VStr(n + 1), n, p: mk_P(n) } }
fn mk_E(n: i64) -> E {
    if n % 5 == 0 { return E::Z; }
    if n % 5 == 1 { return E::A(mk_Str(n)); }
    if n % 5 == 2 { return E::B(mk_Str(n), n); }
    if n % 5 == 3 { return E::D(mk_P(n)); }
    E::C(mk_E(n / 2), mk_E(n - 3))
}
fn mk_N(n: i64) -> N { N { k: mk_K(n), s: mk_Str(n) } }
fn mk_K(n: i64) -> K {
    if n % 5 == 0 { return K::Num(n); }
    if n % 5 == 1 { return K::Leaf(mk_Str(n)); }
    if n % 5 == 2 { return K::Opt(some(mk_Str(n))); }
    if n % 5 == 3 { return K::Sub(mk_N(n - 2)); }
    K::Two(mk_N(n - 3), mk_Str(n))
}
fn mk_VStr(n: i64) -> vec<string> { let mut v: vec<string> = []; for i in 0..n % 4 + 1 { push(&mut v, mk_Str(i + n)); } v }
fn mk_VE(n: i64) -> vec<E> { [mk_E(n), mk_E(n + 1), mk_E(n + 2)] }
fn mk_VP(n: i64) -> vec<P> { [mk_P(n), mk_P(n + 1)] }
fn mk_VS(n: i64) -> vec<S> { [mk_S(n), mk_S(n + 1)] }
fn mk_OStr(n: i64) -> option<string> { if n % 3 == 0 { none } else { some(mk_Str(n)) } }
fn mk_ON(n: i64) -> option<N> { if n % 3 == 0 { none } else { some(mk_N(n)) } }
fn mk_OP(n: i64) -> option<P> { if n % 3 == 0 { none } else { some(mk_P(n)) } }
fn mk_OE(n: i64) -> option<E> { if n % 3 == 0 { none } else { some(mk_E(n)) } }
fn mk_OV(n: i64) -> option<vec<string>> { if n % 3 == 0 { none } else { some(mk_VStr(n)) } }
fn mk_R(n: i64) -> result<string, string> { if n % 4 == 0 { err("bad" + to_string(n)) } else { ok(mk_Str(n)) } }
fn mk_M(n: i64) -> map<string, string> { let mut m: map<string, string> = new_map(); m["k0"] = mk_Str(n); m[mk_Str(n)] = "w"; m }
fn mk_MS(n: i64) -> map<string, S> { let mut m: map<string, S> = new_map(); m["k0"] = mk_S(n); m[mk_Str(n)] = mk_S(n + 1); m }
fn mk_VV(n: i64) -> vec<vec<string>> { [mk_VStr(n), mk_VStr(n + 1)] }
fn take<T>(x: T) -> i64 { let t = to_string(x); len(t) }
fn look<T>(x: &T) -> i64 { let t = to_string(x); len(t) }
fn chg<T>(x: &mut T, y: T) -> i64 { let old = replace(&mut x, y); take(old) }
fn same<T>(x: T) -> T { let y = x; y }
fn two<T>(x: &T, y: T) -> T { if x == y { clone(x) } else { y } }
fn both<T>(x: T, y: &T) -> i64 { take(x) + look(y) }
"#;

#[derive(Clone, Debug)]
struct Var {
    name: String,
    ty: T,
}

#[derive(Clone, Debug)]
struct Part {
    head: String,
    binds: Vec<Var>,
    body: Vec<St>,
}

#[derive(Clone, Debug)]
struct St {
    decl: Option<Var>,
    /// What is written, without parts.
    text: String,
    parts: Vec<Part>,
    tail: String,
}

impl St {
    fn line(text: String) -> St {
        St {
            decl: None,
            text,
            parts: Vec::new(),
            tail: String::new(),
        }
    }

    fn write(&self, out: &mut String) {
        out.push_str(&self.text);
        for p in &self.parts {
            out.push_str(&p.head);
            out.push('\n');
            for s in &p.body {
                s.write(out);
            }
        }
        out.push_str(&self.tail);
        out.push('\n');
    }
}

#[derive(Clone, Debug)]
struct Fun {
    head: String,
    params: Vec<Var>,
    body: Vec<St>,
    tail: String,
    types: &'static [T],
    kind: usize,
}

struct Gen {
    rng: Rng,
    next: usize,
    scope: Vec<Var>,
    types: &'static [T],
    /// 0: returns nothing, 1: a number, 2: a result, 3: T
    kind: usize,
    in_loop: bool,
}

fn name(t: T) -> &'static str {
    match t {
        Int => "i64",
        Str => "string",
        P => "P",
        S => "S",
        E => "E",
        N => "N",
        K => "K",
        VStr => "vec<string>",
        VE => "vec<E>",
        VP => "vec<P>",
        VS => "vec<S>",
        OStr => "option<string>",
        ON => "option<N>",
        OP => "option<P>",
        OE => "option<E>",
        R => "result<string, string>",
        M => "map<string, string>",
        MS => "map<string, S>",
        W => "W",
        VW => "vec<W>",
        OW => "option<W>",
        VV => "vec<vec<string>>",
        OV => "option<vec<string>>",
        G => "T",
        VG => "vec<T>",
        OG => "option<T>",
        BG => "Bx<T>",
    }
}

fn element(t: T) -> Option<T> {
    Some(match t {
        VStr => Str,
        VE => E,
        VP => P,
        VS => S,
        VV => VStr,
        VG => G,
        VW => W,
        _ => return None,
    })
}

fn list_of(t: T) -> Option<T> {
    Some(match t {
        Str => VStr,
        E => VE,
        P => VP,
        S => VS,
        VStr => VV,
        G => VG,
        W => VW,
        _ => return None,
    })
}

fn option_of(t: T) -> Option<T> {
    Some(match t {
        Str => OStr,
        N => ON,
        P => OP,
        E => OE,
        VStr => OV,
        G => OG,
        W => OW,
        _ => return None,
    })
}

fn fields(t: T) -> &'static [(&'static str, T)] {
    match t {
        P => &[("x", Int), ("y", Int)],
        S => &[("a", Str), ("b", Str), ("v", VStr), ("n", Int), ("p", P)],
        N => &[("k", K), ("s", Str)],
        W => &[
            ("m", M),
            ("a", Str),
            ("n1", Int),
            ("n4", Int),
            ("o", ON),
            ("e", E),
            ("vp", VP),
        ],
        BG => &[("item", G), ("more", VG)],
        _ => &[],
    }
}

fn variants(t: T) -> &'static [(&'static str, &'static [T])] {
    match t {
        E => &[
            ("E::A", &[Str]),
            ("E::B", &[Str, Int]),
            ("E::C", &[E, E]),
            ("E::D", &[P]),
            ("E::Z", &[]),
        ],
        K => &[
            ("K::Leaf", &[Str]),
            ("K::Num", &[Int]),
            ("K::Sub", &[N]),
            ("K::Opt", &[OStr]),
            ("K::Two", &[N, Str]),
        ],
        OStr => &[("some", &[Str]), ("none", &[])],
        ON => &[("some", &[N]), ("none", &[])],
        OP => &[("none", &[]), ("some", &[P])],
        OE => &[("some", &[E]), ("none", &[])],
        OV => &[("some", &[VStr]), ("none", &[])],
        OG => &[("some", &[G]), ("none", &[])],
        OW => &[("none", &[]), ("some", &[W])],
        R => &[("ok", &[Str]), ("err", &[Str])],
        _ => &[],
    }
}

impl Gen {
    fn fresh(&mut self, p: &str) -> String {
        self.next += 1;
        format!("{p}{}", self.next)
    }

    fn any(&mut self) -> T {
        self.types[self.rng.below(self.types.len())]
    }

    /// Every place of type `t` that can be named.
    fn places(&self, t: T) -> Vec<String> {
        fn go(text: String, ty: T, want: T, depth: usize, out: &mut Vec<String>) {
            if ty == want {
                out.push(text.clone());
            }
            if depth == 0 {
                return;
            }
            for (f, ft) in fields(ty) {
                go(format!("{text}.{f}"), *ft, want, depth - 1, out);
            }
            if let Some(e) = element(ty) {
                go(format!("{text}[0]"), e, want, depth - 1, out);
            }
            if ty == M {
                go(format!("{text}[\"k0\"]"), Str, want, depth - 1, out);
            }
            if ty == MS {
                go(format!("{text}[\"k0\"]"), S, want, depth - 1, out);
            }
        }
        let mut out = Vec::new();
        for v in &self.scope {
            go(v.name.clone(), v.ty, t, 3, &mut out);
        }
        out
    }

    fn place(&mut self, t: T) -> Option<String> {
        let all = self.places(t);
        if all.is_empty() {
            return None;
        }
        // The shorter ones more often.
        let a = self.rng.below(all.len());
        let b = self.rng.below(all.len());
        Some(all[if all[a].len() <= all[b].len() { a } else { b }].clone())
    }

    fn make(&mut self, t: T) -> String {
        match t {
            Int => self.rng.below(9).to_string(),
            _ if element(t).is_some() && self.rng.pct(12) => "[]".to_string(),
            _ if variants(t).iter().any(|v| v.0 == "none") && self.rng.pct(12) => {
                "none".to_string()
            }
            Str if self.rng.pct(30) => self.rng.pick(&["\"lit\"", "\"\"", "\"k0\""]).to_string(),
            G => match self.place(G) {
                Some(p) => format!("clone({p})"),
                None => "nothing".to_string(),
            },
            VG => {
                let g = self.make(G);
                format!("[{g}, {}]", self.make(G))
            }
            OG => {
                let g = self.make(G);
                format!("some({g})")
            }
            BG => {
                let g = self.make(G);
                format!("Bx {{ item: {g}, more: {} }}", self.make(VG))
            }
            _ => format!("mk_{t:?}({})", self.rng.below(12)),
        }
    }

    fn cond(&mut self, d: usize) -> String {
        match self.rng.below(9) {
            0 => "true".to_string(),
            1 => "false".to_string(),
            2 | 3 if d > 0 => {
                let t = self.any();
                let a = self.expr(t, d - 1);
                let op = if matches!(t, Int | Str | P | S | E | VStr) {
                    self.rng.pick(&["==", "!=", "<"])
                } else {
                    "=="
                };
                format!("{a} {op} {}", self.expr(t, d - 1))
            }
            4 if d > 0 => {
                let a = self.cond(d - 1);
                let op = self.rng.pick(&["&&", "||"]);
                format!("({a}) {op} ({})", self.cond(d - 1))
            }
            _ => {
                let i = self.expr(Int, d.min(1));
                format!("({i}) % {} == 0", 1 + self.rng.below(3))
            }
        }
    }

    fn lent(&mut self, t: T, d: usize) -> String {
        match self.place(t) {
            Some(p) if self.rng.pct(75) => p,
            _ => self.expr(t, d),
        }
    }

    fn expr(&mut self, t: T, d: usize) -> String {
        let roll = self.rng.below(100);
        if d == 0 || roll < 38 {
            let place = self.place(t);
            return match place {
                Some(p) if self.rng.pct(65) => p,
                Some(p) if self.rng.pct(50) => format!("clone({p})"),
                _ => self.make(t),
            };
        }
        let d = d - 1;
        match roll {
            38..=43 => {
                let c = self.cond(d);
                let a = self.expr(t, d);
                format!("(if {c} {{ {a} }} else {{ {} }})", self.expr(t, d))
            }
            44..=48 => {
                let c = self.cond(0);
                let s = self.simple(d);
                let a = self.expr(t, d);
                format!("(if {c} {{ {s} {a} }} else {{ {} }})", self.expr(t, d))
            }
            49..=54 => format!("same({})", self.expr(t, d)),
            55..=57 => {
                let a = self.lent(t, d);
                format!("two({a}, {})", self.expr(t, d))
            }
            58..=62 => match self.place(t) {
                Some(p) => format!("replace(&mut {p}, {})", self.expr(t, d)),
                None => self.make(t),
            },
            63..=69 => self.match_value(t, d),
            70 => match option_of(t).filter(|o| self.types.contains(o)) {
                Some(o) => {
                    let jump = match (self.rng.below(3), self.kind) {
                        (0, 0) => "return".to_string(),
                        (0, 1) => "return 7".to_string(),
                        (0, 2) => "return err(\"out\")".to_string(),
                        (0, _) => format!("return {}", self.make(G)),
                        (1, _) => "break".to_string(),
                        _ => "continue".to_string(),
                    };
                    let q = self.fresh("q");
                    let o = self.expr(o, d);
                    format!("(match {o} {{ some({q}) => {q}, none => {jump}, }})")
                }
                None => self.make(t),
            },
            71..=73 => match list_of(t).and_then(|l| self.place(l)) {
                Some(v) if self.rng.pct(50) => {
                    format!("unwrap_or(pop(&mut {v}), {})", self.expr(t, d))
                }
                Some(v) => format!("remove(&mut {v}, 0)"),
                None => self.make(t),
            },
            74..=76 => match option_of(t) {
                Some(o) if self.types.contains(&o) => {
                    let e = self.expr(o, d);
                    format!("unwrap_or({e}, {})", self.expr(t, d))
                }
                _ => self.make(t),
            },
            _ => self.own(t, d),
        }
    }

    fn own(&mut self, t: T, d: usize) -> String {
        if let Some(e) = element(t) {
            return match self.rng.below(6) {
                0 => format!("[{}; 2]", self.expr(e, d)),
                1 => {
                    let l = self.lent(t, d);
                    format!("slice({l}, 0, 1)")
                }
                _ => {
                    let n = 1 + self.rng.below(3);
                    let all: Vec<String> = (0..n).map(|_| self.expr(e, d)).collect();
                    if self.rng.pct(50) {
                        format!("[{}]", all.join(", "))
                    } else {
                        format!("same([{}])", all.join(", "))
                    }
                }
            };
        }
        let all = variants(t);
        if !all.is_empty() {
            let (v, slots) = all[self.rng.below(all.len())];
            if slots.is_empty() {
                return v.to_string();
            }
            let holds: Vec<String> = slots.iter().map(|s| self.expr(*s, d)).collect();
            return format!("{v}({})", holds.join(", "));
        }
        match t {
            P | S | N | BG => {
                let mut fs: Vec<String> = fields(t)
                    .iter()
                    .map(|(f, ft)| format!("{f}: {}", self.expr(*ft, d)))
                    .collect();
                if self.rng.pct(30) {
                    fs.reverse();
                }
                let n = match t {
                    P => "P",
                    S => "S",
                    N => "N",
                    _ => "Bx",
                };
                format!("{n} {{ {} }}", fs.join(", "))
            }
            Int => match self.rng.below(7) {
                0 => {
                    let t = self.any();
                    format!("take({})", self.expr(t, d))
                }
                1 => {
                    let t = self.any();
                    format!("look({})", self.lent(t, d))
                }
                2 | 3 => {
                    let t = self.any();
                    match self.place(t) {
                        Some(p) => format!("chg(&mut {p}, {})", self.expr(t, d)),
                        None => "1".to_string(),
                    }
                }
                4 => {
                    let t = self.any();
                    let a = self.expr(t, d);
                    format!("both({a}, {})", self.lent(t, d))
                }
                _ => {
                    let a = self.expr(Int, d);
                    format!("({a} + {})", self.expr(Int, d))
                }
            },
            Str => match self.rng.below(7) {
                0..=2 => {
                    let a = self.expr(Str, d);
                    format!("({a} + {})", self.expr(Str, d))
                }
                3 => {
                    let t = self.any();
                    format!("to_string({})", self.lent(t, d))
                }
                4 => {
                    let t = self.any();
                    let a = self.lent(t, d);
                    format!("format(\"<{{}}|{{}}>\", {a}, {})", self.expr(Int, d))
                }
                5 if self.kind == 2 => format!("{}?", self.expr(R, d)),
                _ => self.make(Str),
            },
            _ => self.make(t),
        }
    }

    fn pattern(&mut self, v: &str, slots: &[T]) -> (String, Vec<Var>) {
        if slots.is_empty() {
            return (v.to_string(), Vec::new());
        }
        if self.rng.pct(8) {
            return (v.to_string(), Vec::new());
        }
        let mut binds = Vec::new();
        let names: Vec<String> = slots
            .iter()
            .map(|s| {
                if self.rng.pct(15) {
                    return "_".to_string();
                }
                let name = self.fresh("b");
                binds.push(Var {
                    name: name.clone(),
                    ty: *s,
                });
                name
            })
            .collect();
        (format!("{v}({})", names.join(", ")), binds)
    }

    /// The patterns of a `match` over `t`.
    fn patterns(&mut self, t: T) -> Vec<(String, Vec<Var>)> {
        if t == Str || t == Int {
            let name = self.fresh("w");
            let lit = if t == Str { "\"lit\"" } else { "3" };
            let last = if self.rng.pct(75) {
                (name.clone(), vec![Var { name, ty: t }])
            } else {
                ("_".to_string(), Vec::new())
            };
            return vec![(lit.to_string(), Vec::new()), last];
        }
        let mut all = variants(t).to_vec();
        for i in (1..all.len()).rev() {
            let j = self.rng.below(i + 1);
            all.swap(i, j);
        }
        let stop = if self.rng.pct(30) {
            1 + self.rng.below(all.len())
        } else {
            all.len()
        };
        let mut out: Vec<(String, Vec<Var>)> = all[..stop]
            .iter()
            .map(|(v, s)| self.pattern(v, s))
            .collect();
        if stop < all.len() {
            if self.rng.pct(50) {
                let name = self.fresh("w");
                out.push((name.clone(), vec![Var { name, ty: t }]));
            } else {
                out.push(("_".to_string(), Vec::new()));
            }
        }
        out
    }

    fn subject(&mut self, d: usize) -> (String, T) {
        loop {
            let t = self.any();
            if variants(t).is_empty() && t != Str && !(t == Int && self.rng.pct(20)) {
                continue;
            }
            let s = match self.place(t) {
                Some(p) => match self.rng.below(10) {
                    0 | 1 => format!("&mut {p}"),
                    2 => format!("&{p}"),
                    _ => p,
                },
                None => self.expr(t, d),
            };
            return (s, t);
        }
    }

    fn match_value(&mut self, t: T, d: usize) -> String {
        let (s, st) = self.subject(d);
        let mut out = format!("(match {s} {{ ");
        for (p, binds) in self.patterns(st) {
            let mark = self.scope.len();
            self.scope.extend(binds);
            let body = if self.rng.pct(20) {
                format!("{{ {} {} }}", self.simple(0), self.expr(t, d))
            } else {
                self.expr(t, d)
            };
            out += &format!("{p} => {body}, ");
            self.scope.truncate(mark);
        }
        out + "})"
    }

    /// A statement on one line that declares nothing.
    fn simple(&mut self, d: usize) -> String {
        let t = self.any();
        match self.rng.below(16) {
            0..=4 => match self.place(t) {
                Some(p) => format!("{p} = {};", self.expr(t, d)),
                None => format!("print({});", self.expr(t, d)),
            },
            5 | 6 => match self.place(t) {
                Some(p) => format!("chg(&mut {p}, {});", self.expr(t, d)),
                None => format!("take({});", self.expr(t, d)),
            },
            7 | 8 => format!("take({});", self.expr(t, d)),
            9 | 10 => {
                let lists: Vec<T> = self
                    .types
                    .iter()
                    .copied()
                    .filter(|t| element(*t).is_some())
                    .collect();
                let l = lists[self.rng.below(lists.len())];
                let e = element(l).expect("a list");
                match self.place(l) {
                    Some(p) => match self.rng.below(4) {
                        0 => format!("append(&mut {p}, {});", self.lent(l, d)),
                        1 => format!("insert(&mut {p}, 0, {});", self.expr(e, d)),
                        2 => format!("{p}.push({});", self.expr(e, d)),
                        _ => format!("push(&mut {p}, {});", self.expr(e, d)),
                    },
                    None => format!("print({});", self.expr(t, d)),
                }
            }
            11 => match self.place(Str) {
                Some(p) => format!("{p} += {};", self.expr(Str, d)),
                None => format!("print({});", self.expr(t, d)),
            },
            12 => {
                let maps = self.places(M);
                if maps.is_empty() {
                    return format!("print({});", self.expr(t, d));
                }
                let m = maps[self.rng.below(maps.len())].clone();
                let k = self.lent(Str, d);
                format!("{m}[{k}] = {};", self.expr(Str, d))
            }
            13 => format!("print(\"{{}} {{}}\", {}, {});", self.lent(t, d), {
                let u = self.any();
                self.expr(u, d)
            }),
            14 => format!("let _ = {};", self.expr(t, d)),
            _ => format!("print({});", self.lent(t, d)),
        }
    }

    fn body(&mut self, binds: &[Var], n: usize) -> Vec<St> {
        let mark = self.scope.len();
        self.scope.extend(binds.iter().cloned());
        let out = (0..n).map(|_| St::line(self.simple(1))).collect();
        self.scope.truncate(mark);
        out
    }

    /// One or two statements to insert.
    fn statement(&mut self) -> Vec<St> {
        let n = self.rng.below(3);
        match self.rng.below(100) {
            0..=24 => {
                let t = self.any();
                // Another name for a place.
                if self.rng.pct(30) {
                    if let Some(p) = self.place(t) {
                        let v = self.fresh("r");
                        let how = self.rng.pick(&["&mut ", "&mut ", "&"]);
                        return vec![St {
                            decl: Some(Var {
                                name: v.clone(),
                                ty: t,
                            }),
                            text: format!("let {v} = {how}{p};"),
                            parts: vec![],
                            tail: String::new(),
                        }];
                    }
                }
                let e = self.expr(t, 2);
                let v = self.fresh("x");
                let mutable = if self.rng.pct(70) { "mut " } else { "" };
                vec![St {
                    decl: Some(Var {
                        name: v.clone(),
                        ty: t,
                    }),
                    text: if self.rng.pct(40) {
                        format!("let {mutable}{v} = {e};")
                    } else {
                        format!("let {mutable}{v}: {} = {e};", name(t))
                    },
                    parts: vec![],
                    tail: String::new(),
                }]
            }
            25..=54 => vec![St::line(self.simple(2))],
            55..=62 => {
                let c = self.cond(1);
                let mut parts = vec![Part {
                    head: format!("if {c} {{"),
                    binds: vec![],
                    body: self.body(&[], n),
                }];
                if self.rng.pct(50) {
                    parts.push(Part {
                        head: "} else {".to_string(),
                        binds: vec![],
                        body: self.body(&[], 1),
                    });
                }
                vec![St {
                    decl: None,
                    text: String::new(),
                    parts,
                    tail: "}".to_string(),
                }]
            }
            63 if self.kind > 0 => {
                let c = self.cond(1);
                let (f, params): (&str, &[(char, T)]) = match self.kind {
                    1 => (
                        "g",
                        &[
                            ('o', N),
                            ('l', E),
                            ('m', S),
                            ('m', ON),
                            ('m', VE),
                            ('o', VStr),
                            ('m', K),
                        ],
                    ),
                    2 => ("t", &[('o', R), ('l', VStr), ('o', M), ('o', E), ('m', S)]),
                    _ => (
                        "h",
                        &[
                            ('o', G),
                            ('o', VG),
                            ('o', OG),
                            ('m', G),
                            ('l', G),
                            ('m', VG),
                            ('o', BG),
                        ],
                    ),
                };
                let mut args = vec!["d - 1".to_string()];
                for (how, t) in params {
                    args.push(match how {
                        'o' => self.expr(*t, 1),
                        'l' => self.lent(*t, 1),
                        _ => self.place(*t).map_or("0".into(), |p| format!("&mut {p}")),
                    });
                }
                let jump = format!("return {f}({});", args.join(", "));
                vec![St {
                    decl: None,
                    text: String::new(),
                    parts: vec![Part {
                        head: format!("if d > 0 && ({c}) {{"),
                        binds: vec![],
                        body: vec![St::line(jump)],
                    }],
                    tail: "}".to_string(),
                }]
            }
            63..=65 => {
                let c = self.cond(1);
                let jump = match self.rng.below(5) {
                    0 if self.kind == 0 => "return;".to_string(),
                    1 if self.kind == 1 => format!("return {};", self.expr(Int, 1)),
                    2 if self.kind == 2 => format!("return {};", {
                        let e = self.expr(Str, 1);
                        format!("err({e})")
                    }),
                    3 if self.kind == 3 => format!("return {};", self.expr(G, 1)),
                    0..=2 => "break;".to_string(),
                    _ => "continue;".to_string(),
                };
                vec![St {
                    decl: None,
                    text: String::new(),
                    parts: vec![Part {
                        head: format!("if {c} {{"),
                        binds: vec![],
                        body: vec![St::line(jump)],
                    }],
                    tail: "}".to_string(),
                }]
            }
            66..=69 => {
                let (s, t) = self.subject(1);
                let vs = variants(t);
                if vs.is_empty() {
                    return vec![St::line(self.simple(2))];
                }
                let (v, slots) = vs[self.rng.below(vs.len())];
                let (p, binds) = self.pattern(v, slots);
                let word = if self.rng.pct(75) { "if" } else { "while" };
                let mut parts = vec![Part {
                    head: format!("{word} let {p} = {s} {{"),
                    body: self.body(&binds, 1 + n),
                    binds,
                }];
                if word == "if" && self.rng.pct(40) {
                    parts.push(Part {
                        head: "} else {".to_string(),
                        binds: vec![],
                        body: self.body(&[], 1),
                    });
                }
                vec![St {
                    decl: None,
                    text: String::new(),
                    parts,
                    tail: "}".to_string(),
                }]
            }
            70..=80 => {
                let (s, t) = self.subject(1);
                let mut parts = Vec::new();
                for (i, (p, binds)) in self.patterns(t).into_iter().enumerate() {
                    let open = if i == 0 {
                        format!("match {s} {{\n")
                    } else {
                        "}\n".to_string()
                    };
                    let k = self.rng.below(3);
                    let body = self.body(&binds, k);
                    parts.push(Part {
                        head: format!("{open}{p} => {{"),
                        binds,
                        body,
                    });
                }
                vec![St {
                    decl: None,
                    text: String::new(),
                    parts,
                    tail: "}\n}".to_string(),
                }]
            }
            81..=93 => {
                let lists: Vec<T> = self
                    .types
                    .iter()
                    .copied()
                    .filter(|t| element(*t).is_some() || matches!(t, M | MS))
                    .collect();
                let l = lists[self.rng.below(lists.len())];
                let place = self.place(l);
                let items = match place {
                    Some(p) => match self.rng.below(10) {
                        0..=2 => format!("&mut {p}"),
                        3 => format!("&{p}"),
                        _ => p,
                    },
                    None => self.expr(l, 1),
                };
                let x = self.fresh("i");
                let (head, binds) = match (l, element(l)) {
                    (_, Some(e)) if self.rng.pct(80) => (
                        format!("for {x} in {items} {{"),
                        vec![Var { name: x, ty: e }],
                    ),
                    (_, Some(e)) => {
                        let j = self.fresh("j");
                        (
                            format!("for {j}, {x} in {items} {{"),
                            vec![Var { name: j, ty: Int }, Var { name: x, ty: e }],
                        )
                    }
                    (_, None) => {
                        let j = self.fresh("j");
                        let v = if l == M { Str } else { S };
                        (
                            format!("for {j}, {x} in {items} {{"),
                            vec![Var { name: j, ty: Str }, Var { name: x, ty: v }],
                        )
                    }
                };
                let body = self.body(&binds, 1 + n);
                vec![St {
                    decl: None,
                    text: String::new(),
                    parts: vec![Part { head, binds, body }],
                    tail: "}".to_string(),
                }]
            }
            94..=95 => {
                let body = self.body(&[], 1 + n);
                let i = self.fresh("r");
                vec![St {
                    decl: None,
                    text: String::new(),
                    parts: vec![Part {
                        head: format!("for {i} in 0..2 {{"),
                        binds: vec![],
                        body,
                    }],
                    tail: "}".to_string(),
                }]
            }
            _ => {
                let c = self.fresh("c");
                let more = if self.rng.pct(30) {
                    format!(" && ({})", self.cond(1))
                } else {
                    String::new()
                };
                let body = self.body(&[], 1 + n);
                let head = if self.rng.pct(50) {
                    format!("while {c} < 2{more} {{\n{c} += 1;")
                } else {
                    format!("loop {{\nif {c} >= 2 {{ break; }}\n{c} += 1;")
                };
                vec![
                    St::line(format!("let mut {c} = 0;")),
                    St {
                        decl: None,
                        text: String::new(),
                        parts: vec![Part {
                            head,
                            binds: vec![],
                            body,
                        }],
                        tail: "}".to_string(),
                    },
                ]
            }
        }
    }

    /// Puts new statements somewhere into a body.
    fn insert(&mut self, body: &mut Vec<St>) {
        let mark = self.scope.len();
        let deep: Vec<usize> = (0..body.len())
            .filter(|i| !body[*i].parts.is_empty())
            .collect();
        if !deep.is_empty() && self.rng.pct(65) {
            let i = deep[self.rng.below(deep.len())];
            let decls = body[..i].iter().filter_map(|s| s.decl.clone());
            self.scope.extend(decls);
            let k = self.rng.below(body[i].parts.len());
            let part = &mut body[i].parts[k];
            self.scope.extend(part.binds.iter().cloned());
            self.insert(&mut part.body);
        } else {
            // Close to the end more often.
            let at = self
                .rng
                .below(body.len() + 1)
                .max(self.rng.below(body.len() + 1));
            let decls = body[..at].iter().filter_map(|s| s.decl.clone());
            self.scope.extend(decls);
            let new = self.statement();
            body.splice(at..at, new);
        }
        self.scope.truncate(mark);
    }
}

fn source(funs: &[Fun]) -> String {
    let mut out = HEAD.to_string();
    for f in funs {
        out += &f.head;
        out.push('\n');
        for s in &f.body {
            s.write(&mut out);
        }
        out += &f.tail;
        out.push('\n');
    }
    out
}

fn var(name: &str, ty: T) -> Var {
    Var {
        name: name.to_string(),
        ty,
    }
}

fn start(which: usize) -> Fun {
    match which {
        0 => Fun {
            head: "fn run() uses io {\nlet mut s = mk_Str(3);\nlet mut n = mk_N(4);\nlet mut e = mk_E(9);\nlet mut v = mk_VStr(2);\nlet mut st = mk_S(1);".into(),
            params: vec![var("s", Str), var("n", N), var("e", E), var("v", VStr), var("st", S), var("CS", S), var("CV", VStr)],
            body: vec![],
            tail: "}\nfn main() uses io { run(); print(heap_live()); }".into(),
            types: &CONCRETE,
            kind: 0,
        },
        1 => Fun {
            head: "fn g(d: i64, r: N, q: &E, p: &mut S, o: &mut option<N>, l: &mut vec<E>, w: vec<string>, k: &mut K) -> i64 uses io {".into(),
            params: vec![var("r", N), var("q", E), var("p", S), var("o", ON), var("l", VE), var("w", VStr), var("k", K)],
            body: vec![],
            tail: "return 0;\n}\nfn run(n: i64) uses io { let mut p = mk_S(n); let mut o = mk_ON(n + 1); let mut l = mk_VE(n); let mut k = mk_K(n + 1); print(g(2, mk_N(n), mk_E(n + 1), &mut p, &mut o, &mut l, mk_VStr(n), &mut k)); print(\"{} {} {} {}\", p, o, l, k); }\nfn main() uses io { for i in 1..5 { run(i); print(heap_live()); } }".into(),
            types: &CONCRETE,
            kind: 1,
        },
        2 => Fun {
            head: "fn t(d: i64, r: result<string, string>, q: &vec<string>, m: map<string, string>, e: E, p: &mut S) -> result<i64, string> uses io {".into(),
            params: vec![var("r", R), var("q", VStr), var("m", M), var("e", E), var("p", S)],
            body: vec![],
            tail: "return ok(1);\n}\nfn run(n: i64) uses io { let mut p = mk_S(n); print(t(2, mk_R(n), mk_VStr(n), mk_M(n), mk_E(n), &mut p)); print(p); }\nfn main() uses io { for i in 1..6 { run(i); print(heap_live()); } }".into(),
            types: &CONCRETE,
            kind: 2,
        },
        _ => Fun {
            head: "fn h<T>(d: i64, x: T, y: vec<T>, o: option<T>, z: &mut T, w: &T, l: &mut vec<T>, b: Bx<T>) -> T uses io {".into(),
            params: vec![var("x", G), var("y", VG), var("o", OG), var("z", G), var("w", G), var("l", VG), var("b", BG)],
            body: vec![],
            tail: "return clone(w);\n}\nfn on<T>(a: T, b: T, c: T) uses io { let mut z = clone(a); let mut l = [clone(b), clone(c)]; print(h(2, clone(a), [clone(c), clone(a), clone(b)], some(clone(b)), &mut z, c, &mut l, Bx { item: clone(b), more: [clone(c), clone(a)] })); print(\"{} {}\", z, l); }\nfn main() uses io { on(1, 2, 3); on(mk_Str(1), mk_Str(2), mk_Str(3)); on(mk_P(1), mk_P(2), mk_P(3)); on(mk_E(1), mk_E(4), mk_E(3)); on(mk_OStr(1), mk_OStr(3), mk_OStr(5)); on(mk_U(1), mk_U(2), mk_U(3)); on(mk_W(1), mk_W(2), mk_W(3)); on(mk_K(3), mk_K(4), mk_K(2)); print(heap_live()); }".into(),
            types: &GENERIC,
            kind: 3,
        },
    }
}

fn accepts(src: &str) -> bool {
    let Ok(p) = project_from(src) else {
        return false;
    };
    graft::check::check_project(&p).is_empty()
}

static TRAPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// What goes wrong when the program runs.
fn wrong(src: &str) -> Option<String> {
    let src = src.to_string();
    let run = catch_unwind(AssertUnwindSafe(|| {
        let p = project_from(&src).ok()?;
        if !graft::check::check_project(&p).is_empty() {
            return None;
        }
        let want = match catch_unwind(AssertUnwindSafe(|| interp::interpret_full(&p.items))) {
            Ok(w) => w?,
            Err(e) => {
                let what = e
                    .downcast_ref::<String>()
                    .cloned()
                    .or(e.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                if what.contains("too large") {
                    return None;
                }
                return Some(format!("INTERPRETER panicked: {what}"));
            }
        };
        TRAPS[usize::from(want.code == 101)].fetch_add(1, Ordering::Relaxed);
        for release in [false, true] {
            let got = run_tier(&src, release);
            if !got.same_but_place(&want) {
                let at = got.out.lines().zip(want.out.lines()).find(|(a, b)| a != b);
                let how = match at {
                    Some((a, b)) => format!("{a:?} not {b:?}"),
                    None => format!(
                        "{} lines not {}",
                        got.out.lines().count(),
                        want.out.lines().count()
                    ),
                };
                return Some(format!(
                    "release {release}: {how}; exit {} {:?}, not {} {:?}",
                    got.code, got.err, want.code, want.err
                ));
            }
        }
        None
    }));
    run.unwrap_or_else(|e| {
        let what = e
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_else(|| "something".into());
        Some(format!(
            "PANIC {}",
            what.chars().take(200).collect::<String>()
        ))
    })
}

/// Every program that is smaller by one statement.
fn smaller(body: &[St]) -> Vec<Vec<St>> {
    let mut out = Vec::new();
    for i in 0..body.len() {
        let mut less = body.to_vec();
        less.remove(i);
        out.push(less);
        for (k, p) in body[i].parts.iter().enumerate() {
            let mut flat = body.to_vec();
            flat.splice(i..=i, p.body.clone());
            out.push(flat);
            for b in smaller(&p.body) {
                let mut less = body.to_vec();
                less[i].parts[k].body = b;
                out.push(less);
            }
        }
    }
    out
}

fn shrink(mut f: Fun) -> (Fun, String) {
    let first = wrong(&source(std::slice::from_ref(&f))).unwrap_or_default();
    let is_ours = first.contains("INTERPRETER");
    let mut why = first;
    loop {
        let mut done = true;
        for body in smaller(&f.body) {
            let candidate = Fun { body, ..f.clone() };
            let src = source(std::slice::from_ref(&candidate));
            if !accepts(&src) {
                continue;
            }
            if let Some(w) = wrong(&src) {
                if w.contains("INTERPRETER") == is_ours {
                    f = candidate;
                    why = w;
                    done = false;
                    break;
                }
            }
        }
        if done {
            return (f, why);
        }
    }
}

fn number(name: &str, other: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(other)
}

#[test]
fn what_the_checker_accepts_runs_as_it_should() {
    let cases = number("OWN_CASES", 40);
    let first = number("OWN_FIRST", 0);
    let steps = number("OWN_STEPS", 120);
    let dir = std::path::PathBuf::from(
        std::env::var("OWN_OUT").unwrap_or_else(|_| env!("CARGO_TARGET_TMPDIR").into()),
    );
    std::fs::create_dir_all(&dir).unwrap();
    std::panic::set_hook(Box::new(|_| {}));
    let next = std::sync::Arc::new(AtomicU64::new(0));
    let counts = std::sync::Arc::new([const { AtomicU64::new(0) }; 4]);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    let workers: Vec<_> = (0..threads)
        .map(|_| {
            let (next, counts, dir) = (next.clone(), counts.clone(), dir.clone());
            std::thread::spawn(move || {
                on_big_stack(move || loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= cases {
                        return;
                    }
                    let seed = first + i;
                    let mut f = start((seed % 4) as usize);
                    let mut g = Gen {
                        rng: Rng::new(seed),
                        next: 0,
                        scope: f.params.clone(),
                        types: f.types,
                        kind: f.kind,
                        in_loop: false,
                    };
                    let _ = g.in_loop;
                    for _ in 0..steps {
                        let mut body = f.body.clone();
                        g.insert(&mut body);
                        let candidate = Fun { body, ..f.clone() };
                        counts[0].fetch_add(1, Ordering::Relaxed);
                        if accepts(&source(std::slice::from_ref(&candidate))) {
                            counts[1].fetch_add(1, Ordering::Relaxed);
                            f = candidate;
                        }
                    }
                    counts[2].fetch_add(1, Ordering::Relaxed);
                    if wrong(&source(std::slice::from_ref(&f))).is_some() {
                        counts[3].fetch_add(1, Ordering::Relaxed);
                        let (small, why) = shrink(f);
                        let src = source(std::slice::from_ref(&small));
                        let own = src[HEAD.len()..].to_string();
                        std::fs::write(dir.join(format!("own-{seed}.gft")), &src).unwrap();
                        std::fs::write(
                            dir.join(format!("own-{seed}.txt")),
                            format!("seed {seed}: {why}\n{own}"),
                        )
                        .unwrap();
                    }
                })
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
    let c = |i: usize| counts[i].load(Ordering::Relaxed);
    eprintln!(
        "tried {} statements, kept {}; {} programs, {} wrong, traps {:?}; {}",
        c(0),
        c(1),
        c(2),
        c(3),
        TRAPS,
        dir.display()
    );
}

/// Why the first fix that is offered for a program does no good.
fn useless_fix(src: &str) -> Option<String> {
    let p = project_from(src).ok()?;
    let diags = graft::check::check_project(&p);
    let d = diags.iter().find(|d| d.fix.is_some())?;
    let fix = d.fix.as_ref()?;
    let what = format!("{} {} | fix: {}", d.code, d.message, fix.description);
    let items = match graft::patch::apply_all(&p.items, &fix.patch) {
        Ok(i) => i,
        Err(e) => return Some(format!("DOES NOT APPLY {e}: {what}")),
    };
    let text = graft::printer::print_file(&items, &[]);
    let q = match project_from(&text) {
        Ok(q) => q,
        Err(e) => return Some(format!("BREAKS THE SYNTAX {}: {what}", e.message)),
    };
    let after = graft::check::check_project(&q);
    if after
        .iter()
        .any(|a| a.code == d.code && a.message == d.message && a.node == d.node)
    {
        return Some(format!("STAYS: {what}"));
    }
    let fresh = after.iter().find(|a| {
        !diags
            .iter()
            .any(|b| a.code == b.code && a.message == b.message)
    });
    fresh.map(|a| format!("NEW {} {}: {what}", a.code, a.message))
}

#[test]
#[ignore]
fn fixes_help() {
    let cases = number("OWN_CASES", 40);
    let first = number("OWN_FIRST", 0);
    let dir = std::path::PathBuf::from(
        std::env::var("OWN_OUT").unwrap_or_else(|_| env!("CARGO_TARGET_TMPDIR").into()),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let (mut offered, mut refused) = (0, 0);
    let mut codes: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    for seed in first..first + cases {
        let mut f = start((seed % 4) as usize);
        let mut g = Gen {
            rng: Rng::new(seed),
            next: 0,
            scope: f.params.clone(),
            types: f.types,
            kind: f.kind,
            in_loop: false,
        };
        for _ in 0..40 {
            let mut body = f.body.clone();
            g.insert(&mut body);
            let candidate = Fun { body, ..f.clone() };
            let src = source(std::slice::from_ref(&candidate));
            if accepts(&src) {
                f = candidate;
                continue;
            }
            let Ok(p) = project_from(&src) else { continue };
            refused += 1;
            for d in graft::check::check_project(&p) {
                let c = codes.entry(d.code.clone()).or_default();
                c.0 += 1;
                c.1 += usize::from(d.fix.is_some());
                offered += usize::from(d.fix.is_some());
            }
            let Some(why) = useless_fix(&src) else {
                continue;
            };
            // One of each kind, by the words without names.
            let kind: String = {
                let mut out = String::new();
                let mut quoted = false;
                for c in why.chars() {
                    if c == '`' {
                        quoted = !quoted;
                        continue;
                    }
                    if !quoted && !c.is_ascii_digit() {
                        out.push(c);
                    }
                }
                out
            };
            let n = seen.entry(kind.clone()).or_default();
            *n += 1;
            if *n > 1 {
                continue;
            }
            // Smaller, as long as it goes wrong the same way.
            let head: String = kind.chars().take(24).collect();
            let mut small = candidate;
            loop {
                let next = smaller(&small.body)
                    .into_iter()
                    .map(|body| Fun {
                        body,
                        ..small.clone()
                    })
                    .find(|c| {
                        let w = useless_fix(&source(std::slice::from_ref(c)));
                        w.is_some_and(|w| w.replace('`', "").starts_with(head.trim_end()))
                    });
                match next {
                    Some(c) => small = c,
                    None => break,
                }
            }
            let src = source(std::slice::from_ref(&small));
            let why = useless_fix(&src).unwrap_or_default();
            let id = seen.len();
            std::fs::write(
                dir.join(format!("fix-{id:03}.txt")),
                format!("{why}\n{}", &src[HEAD.len()..]),
            )
            .unwrap();
            std::fs::write(dir.join(format!("fix-{id:03}.gft")), &src).unwrap();
        }
    }
    let mut all: Vec<_> = seen.into_iter().collect();
    all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (k, n) in all.iter().take(40) {
        println!("{n:6} {k}");
    }
    println!("refused {refused}, fixes offered {offered}; by code (errors, with fix): {codes:?}");
}
