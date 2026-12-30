//! Random programs without errors that end, for differential testing.
//!
//! A program starts from a handful of random types: structs, enums, lists, maps and
//! so on, nested in each other. Every type gets functions that make a value, look at
//! one, change one and take one, and random functions then pass values of these types
//! around. Functions only call those before them and every loop is bounded, so no
//! program runs forever. The generator keeps track of who owns what, so every program
//! obeys the rules the checker enforces, and `main` prints what is left on the heap
//! after each part, which must be nothing.
//!
//! Numbers at the edges are used more often than others on purpose: they are where
//! code generators go wrong.
#![allow(dead_code)]

mod bounds;
mod numbers;
mod sequences;
mod types;

use std::collections::HashSet;

pub use types::{held, Types, T};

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

    pub fn pick<'x>(&mut self, xs: &[&'x str]) -> &'x str {
        xs[self.below(xs.len())]
    }
}

const NUMBERS: [&str; 26] = [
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

const FLOATS: [&str; 14] = [
    "0.0",
    "1.0",
    "(-1.0)",
    "0.5",
    "2.25",
    "0.1",
    "1e10",
    "1e-7",
    "3.141592653589793",
    "123456.789",
    "1e300",
    "(-1e-300)",
    "7.0",
    "1000000.0",
];

/// Decoded string literals the generator draws from.
const TEXTS: [&str; 12] = [
    "",
    "x",
    "hi",
    "a b\n",
    "tab\there",
    "quote \" and \\",
    "nul\0inside",
    "braces { } [ ] ;",
    "ünïcode ✓",
    "one,two,,three",
    "  padded ",
    "-42",
];

const CHARACTERS: [&str; 7] = ["'a'", "'z'", "' '", "'é'", "'\\''", "'\\n'", "'0'"];

/// The source spelling of `text`, escaped the way the canonical printer does.
pub fn quoted(text: &str) -> String {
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

/// What a variable has of its value.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hold {
    Own,
    /// It is lent to be looked at.
    Look,
    /// It is lent to be changed.
    Change,
}

#[derive(Clone, Debug)]
struct Var {
    id: usize,
    name: String,
    ty: T,
    hold: Hold,
    mutable: bool,
    /// How many loops were around its declaration.
    loops: usize,
    /// Elements a list has for sure when it is declared.
    min_len: usize,
}

/// How a random function takes a parameter.
#[derive(Clone)]
struct Param {
    ty: T,
    hold: Hold,
}

struct Function {
    name: String,
    params: Vec<Param>,
    ret: T,
}

/// A function made of one expression over numbers: the shape a release build puts in
/// the place of its calls.
struct Pure {
    name: String,
    params: Vec<T>,
    ret: T,
}

struct Gen {
    rng: Rng,
    types: Types,
    /// The constants of the program: a name and what it holds.
    constants: Vec<(String, T)>,
    scopes: Vec<Vec<Var>>,
    moved: HashSet<usize>,
    /// Variables the statement being built has read, which it cannot move any more.
    read: HashSet<usize>,
    /// Variables the expression being built must not name.
    hidden: Vec<usize>,
    /// Variables a loop or a `match` around looks into: they can only be looked at.
    frozen: Vec<usize>,
    /// For each loop around: the variable its `continue` has to count up first.
    loops: Vec<Option<String>>,
    /// The labels of the loops around, each with the loops outside of it.
    labels: Vec<(String, usize)>,
    next_id: usize,
    functions: Vec<Function>,
    pures: Vec<Pure>,
    ret: T,
    /// No variables that can grow: what is built is added to one in a loop.
    small: bool,
    out: String,
}

pub fn program(seed: u64) -> String {
    let mut rng = Rng::new(seed);
    let types = Types::random(&mut rng);
    let mut g = Gen {
        rng,
        types,
        constants: Vec::new(),
        scopes: Vec::new(),
        moved: HashSet::new(),
        read: HashSet::new(),
        hidden: Vec::new(),
        frozen: Vec::new(),
        labels: Vec::new(),
        loops: Vec::new(),
        next_id: 0,
        functions: Vec::new(),
        pures: Vec::new(),
        ret: T::Int,
        small: false,
        out: String::new(),
    };
    g.out = g.constants() + &g.types.source();
    for _ in 0..g.rng.below(4) {
        g.pure();
    }
    for i in 0..1 + g.rng.below(4) {
        if g.rng.pct(20) {
            g.tail_function(i);
        } else {
            g.function(i);
        }
    }
    let mut main = String::from("fn main() uses io {\n");
    for i in 0..g.functions.len() {
        g.part(i);
        main += &format!("part{i}();\nprint(heap_live());\n");
    }
    for i in 0..g.rng.below(3) {
        main += &g.reckon(i);
    }
    for i in 0..g.rng.below(3) {
        main += &g.bounded(i);
    }
    g.out + &main + "}\n"
}

impl Gen {
    fn fresh(&mut self, prefix: &str) -> String {
        self.next_id += 1;
        format!("{prefix}{}", self.next_id)
    }

    // ---- variables --------------------------------------------------------

    fn declare(&mut self, name: &str, ty: &T, hold: Hold, mutable: bool, min_len: usize) -> usize {
        self.next_id += 1;
        let id = self.next_id;
        let var = Var {
            id,
            name: name.to_string(),
            ty: ty.clone(),
            hold,
            mutable,
            loops: self.loops.len(),
            min_len,
        };
        self.scopes.last_mut().expect("a scope").push(var);
        id
    }

    /// The variables that can be named now: the innermost one of a name wins.
    fn visible(&self) -> Vec<Var> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for v in self.scopes.iter().rev().flat_map(|s| s.iter().rev()) {
            if seen.insert(v.name.as_str())
                && !self.moved.contains(&v.id)
                && !self.hidden.contains(&v.id)
            {
                let mut v = v.clone();
                if self.frozen.contains(&v.id) {
                    v.hold = Hold::Look;
                    v.mutable = false;
                }
                out.push(v);
            }
        }
        out
    }

    fn choose(&mut self, fits: impl Fn(&Var) -> bool) -> Option<Var> {
        let all: Vec<Var> = self.visible().into_iter().filter(|v| fits(v)).collect();
        (!all.is_empty()).then(|| all[self.rng.below(all.len())].clone())
    }

    fn can_move(&self, v: &Var) -> bool {
        v.hold == Hold::Own && v.loops == self.loops.len() && !self.read.contains(&v.id)
    }

    /// The path to a value of type `ty` somewhere in a variable.
    fn place(&mut self, ty: &T) -> Option<String> {
        if self.small && self.types.can_grow(ty) {
            return None;
        }
        let mut found: Vec<(usize, String)> = Vec::new();
        for v in self.visible() {
            if v.ty == *ty {
                found.push((v.id, v.name.clone()));
                found.push((v.id, v.name.clone()));
            }
            for (f, t) in self.types.fields(&v.ty) {
                if t == *ty {
                    found.push((v.id, format!("{}.{f}", v.name)));
                }
            }
            if v.ty.element() == Some(ty) && v.min_len > 0 {
                let index = self.index(v.min_len);
                found.push((v.id, format!("{}[{index}]", v.name)));
            }
        }
        if found.is_empty() {
            return None;
        }
        let (id, path) = found.swap_remove(self.rng.below(found.len()));
        self.read.insert(id);
        Some(path)
    }

    /// An index into a list of at least `len`: almost always valid, sometimes just
    /// outside so that errors happen too.
    fn index(&mut self, len: usize) -> String {
        match self.rng.below(100) {
            0 => (len + 40).to_string(),
            1 => "(-1)".to_string(),
            2..=12 => (len - 1).to_string(),
            _ => self.rng.below(len).to_string(),
        }
    }

    // ---- expressions ------------------------------------------------------

    fn number(&mut self) -> String {
        if self.rng.pct(45) {
            self.rng.below(60).to_string()
        } else {
            self.rng.pick(&NUMBERS).to_string()
        }
    }

    fn constants(&mut self) -> String {
        let mut out = String::new();
        for i in 0..self.rng.below(5) {
            let ty = [T::Int, T::Int, T::Str, T::Str, T::Float][self.rng.below(5)].clone();
            let name = format!("K{i}");
            let value = match &ty {
                T::Str => self.text(),
                T::Float => self.rng.pick(&FLOATS).to_string(),
                _ => self.number(),
            };
            out += &format!("const {name}: {} = {value};\n\n", self.types.name(&ty));
            self.constants.push((name, ty));
        }
        out
    }

    fn constant(&mut self, ty: &T) -> Option<String> {
        let all: Vec<&String> = self
            .constants
            .iter()
            .filter(|(_, t)| t == ty)
            .map(|(name, _)| name)
            .collect();
        (!all.is_empty()).then(|| all[self.rng.below(all.len())].clone())
    }

    /// `f(x, ..)`, or `x.f(..)`, which means the same, where `x` is a name or a path.
    fn apply(&mut self, f: &str, x: &str, rest: &[String]) -> String {
        let place = x.trim_start_matches("&mut ").trim_start_matches('&');
        let is_path = place.starts_with(|c: char| c.is_ascii_alphabetic())
            && place
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.[]".contains(c));
        let all = |first: &str| {
            let mut all = vec![first.to_string()];
            all.extend(rest.iter().cloned());
            all.join(", ")
        };
        match is_path && self.rng.pct(35) {
            true => format!("{place}.{f}({})", rest.join(", ")),
            false => format!("{f}({})", all(x)),
        }
    }

    fn text(&mut self) -> String {
        quoted(TEXTS[self.rng.below(TEXTS.len())])
    }

    /// A value of its own of any type.
    fn expr(&mut self, ty: &T, d: u32) -> String {
        if d == 0 {
            return self.leaf(ty);
        }
        match self.rng.below(100) {
            0..=9 => self.leaf(ty),
            10..=12 => self.choice(ty, d),
            13 => {
                let (a, b) = (self.expr(ty, d - 1), self.expr(ty, d - 1));
                format!("either({a}, {b}, {})", self.expr(&T::Bool, d - 1))
            }
            14..=16 => self.tried(ty, d).unwrap_or_else(|| self.leaf(ty)),
            17..=21 => self.match_value(ty, d),
            22..=31 => self.call(ty, d).unwrap_or_else(|| self.leaf(ty)),
            32..=34 => {
                let i = self.types.number(ty);
                format!("pass{i}({})", self.expr(ty, d - 1))
            }
            35..=37 => {
                let option = T::Opt(Box::new(ty.clone()));
                match self.place(&option) {
                    Some(o) if self.types.is_owned(ty) => {
                        format!("unwrap_or(clone({o}), {})", self.expr(ty, d - 1))
                    }
                    Some(o) => format!("unwrap_or({o}, {})", self.expr(ty, d - 1)),
                    None => self.own(ty, d),
                }
            }
            _ => self.own(ty, d),
        }
    }

    /// `value?` inside of something larger, where the function can pass on what went wrong.
    fn tried(&mut self, ty: &T, d: u32) -> Option<String> {
        let whole = match &self.ret {
            T::Opt(_) => T::Opt(Box::new(ty.clone())),
            T::Res(_) => T::Res(Box::new(ty.clone())),
            _ => return None,
        };
        if !self.types.has(&whole) || self.small && self.types.can_grow(ty) {
            return None;
        }
        let i = self.types.number(&whole);
        Some(format!("pass{i}({})?", self.expr(&whole, d - 1)))
    }

    /// A variable, a part of one, or something small.
    fn leaf(&mut self, ty: &T) -> String {
        if self.rng.pct(65) {
            if !self.types.is_owned(ty) {
                if let Some(p) = self.place(ty) {
                    return p;
                }
            } else {
                if self.rng.pct(50) {
                    if let Some(v) = self.take(ty) {
                        return v;
                    }
                }
                if let Some(p) = self.place(ty) {
                    return format!("clone({p})");
                }
            }
        }
        self.plain(ty)
    }

    /// Moves a variable, or a field out of one.
    fn take(&mut self, ty: &T) -> Option<String> {
        if self.small && self.types.can_grow(ty) {
            return None;
        }
        let mut found: Vec<(usize, String)> = Vec::new();
        for v in self.visible().iter().filter(|v| self.can_move(v)) {
            if v.ty == *ty {
                found.push((v.id, v.name.clone()));
            } else {
                for (f, t) in self.types.fields(&v.ty) {
                    if t == *ty {
                        found.push((v.id, format!("{}.{f}", v.name)));
                    }
                }
            }
        }
        if found.is_empty() {
            return None;
        }
        let (id, path) = found.swap_remove(self.rng.below(found.len()));
        self.moved.insert(id);
        Some(path)
    }

    /// A value without variables.
    fn plain(&mut self, ty: &T) -> String {
        if self.rng.pct(15) {
            if let Some(name) = self.constant(ty) {
                return name;
            }
        }
        match ty {
            T::Int => self.number(),
            T::Bool => self.rng.pick(&["true", "false"]).to_string(),
            T::Float => self.rng.pick(&FLOATS).to_string(),
            T::Str if self.rng.pct(70) => self.text(),
            _ => format!("mk{}({})", self.types.number(ty), self.rng.below(9)),
        }
    }

    /// `if .. { a } else { b }`
    fn choice(&mut self, ty: &T, d: u32) -> String {
        let cond = self.expr(&T::Bool, d - 1);
        let before = self.moved.clone();
        let then = self.expr(ty, d - 1);
        let after = std::mem::replace(&mut self.moved, before);
        let other = self.expr(ty, d - 1);
        self.moved.extend(after);
        format!("(if ({cond}) {{ {then} }} else {{ {other} }})")
    }

    /// A `match` over a variable, used as a value.
    fn match_value(&mut self, ty: &T, d: u32) -> String {
        let Some(v) = self.choose(|v| v.ty.has_variants()) else {
            return self.leaf(ty);
        };
        if self.small && self.types.can_grow(&v.ty) {
            return self.leaf(ty);
        }
        let (head, hold) = self.subject(&v);
        let ty = ty.clone();
        let first = self.next_id;
        self.keep(&v, hold);
        let arms = self.arms(&v.ty, hold, |g| format!("{},", g.expr(&ty, d - 1)));
        self.let_go(&v, hold);
        if hold == Hold::Own && !self.moved_since(first) {
            self.moved.remove(&v.id);
            self.read.insert(v.id);
        }
        format!("(match {head} {{\n{arms}}})")
    }

    /// How a `match` or a `for` names what it works on, and what the variables it
    /// declares have of their values.
    fn subject(&mut self, v: &Var) -> (String, Hold) {
        if self.can_move(v) && self.types.is_owned(&v.ty) && self.rng.pct(50) {
            self.moved.insert(v.id);
            return (v.name.clone(), Hold::Own);
        }
        self.read.insert(v.id);
        // What is only looked at stays in its place, with and without a `&`.
        if v.hold == Hold::Own && self.rng.pct(50) {
            return (v.name.clone(), Hold::Look);
        }
        (format!("&{}", v.name), Hold::Look)
    }

    /// While a loop or a `match` works on a variable, it can be read at most.
    fn keep(&mut self, v: &Var, hold: Hold) {
        match v.hold == Hold::Own && hold == Hold::Look {
            true => self.frozen.push(v.id),
            false => self.hidden.push(v.id),
        }
    }

    fn let_go(&mut self, v: &Var, hold: Hold) {
        match v.hold == Hold::Own && hold == Hold::Look {
            true => self.frozen.pop(),
            false => self.hidden.pop(),
        };
    }

    /// A new value for a variable that the loop or the arm around this took apart.
    fn replaced(&mut self, v: &Var, hold: Hold) -> Option<String> {
        let can = v.mutable && hold == Hold::Own && !(self.small && self.types.can_grow(&v.ty));
        (can && self.rng.pct(25)).then(|| format!("{} = {};\n", v.name, self.expr(&v.ty, 1)))
    }

    /// Whether one of the variables declared from `first` on was moved.
    fn moved_since(&self, first: usize) -> bool {
        self.moved.iter().any(|id| *id > first)
    }

    /// One arm for every variant, or a last one for the rest.
    fn arms(&mut self, ty: &T, hold: Hold, mut body: impl FnMut(&mut Gen) -> String) -> String {
        let variants = self.types.variants(ty);
        let rest = self.rng.pct(20).then(|| self.rng.below(variants.len()));
        let before = self.moved.clone();
        let mut after = before.clone();
        let mut out = String::new();
        for (i, (name, slots)) in variants.iter().enumerate() {
            // Before the arm for all of a variant come some for part of it.
            // Those with a condition are first, and there is one without: no arm may cover
            // another one.
            let mut has_condition = true;
            while has_condition && !slots.is_empty() && self.rng.pct(35) {
                has_condition = self.rng.pct(50);
                self.moved = before.clone();
                self.scopes.push(Vec::new());
                let Some(pattern) = self.narrower(name, slots, hold, has_condition) else {
                    self.scopes.pop();
                    break;
                };
                let body = body(self);
                out += &format!("{pattern} => {body}\n");
                self.scopes.pop();
                after.extend(std::mem::take(&mut self.moved));
            }
            self.moved = before.clone();
            self.scopes.push(Vec::new());
            let mut pattern = name.clone();
            let is_rest = rest == Some(i);
            if !slots.is_empty() && !is_rest {
                let names: Vec<String> = slots
                    .iter()
                    .map(|slot| self.bind_inside(slot, hold))
                    .collect();
                pattern = held(name, &names);
            }
            let body = body(self);
            if is_rest {
                pattern = "_".to_string();
            }
            out += &format!("{pattern} => {body}\n");
            self.scopes.pop();
            after.extend(std::mem::take(&mut self.moved));
            if is_rest {
                break;
            }
        }
        self.moved = after;
        out
    }

    /// A call of one of the random functions that give a value of this type.
    fn call(&mut self, ty: &T, d: u32) -> Option<String> {
        let pures: Vec<usize> = (0..self.pures.len())
            .filter(|&i| self.pures[i].ret == *ty)
            .collect();
        if !pures.is_empty() && self.rng.pct(60) {
            let i = pures[self.rng.below(pures.len())];
            let params = self.pures[i].params.clone();
            let args: Vec<String> = params.iter().map(|t| self.expr(t, d - 1)).collect();
            return Some(format!("{}({})", self.pures[i].name, args.join(", ")));
        }
        let fitting: Vec<usize> = (0..self.functions.len())
            .filter(|&i| {
                let f = &self.functions[i];
                f.ret == *ty && f.params.iter().all(|p| p.hold != Hold::Change)
            })
            .collect();
        if fitting.is_empty() || self.small {
            return None;
        }
        let i = fitting[self.rng.below(fitting.len())];
        let args = self.arguments(i, d);
        Some(format!("{}({args})", self.functions[i].name))
    }

    fn arguments(&mut self, function: usize, d: u32) -> String {
        let params = self.functions[function].params.clone();
        let args: Vec<String> = params
            .iter()
            .map(|p| match p.hold {
                Hold::Own => self.expr(&p.ty, d.saturating_sub(1)),
                _ => self.look(&p.ty, d.saturating_sub(1)),
            })
            .collect();
        args.join(", ")
    }

    /// Something to look at: a place, with or without `&`, or a value of its own.
    fn look(&mut self, ty: &T, d: u32) -> String {
        if self.rng.pct(70) {
            if let Some(p) = self.place(ty) {
                return format!("{}{p}", self.rng.pick(&["&", ""]));
            }
        }
        self.expr(ty, d)
    }

    /// What only this type can be made of.
    fn own(&mut self, ty: &T, d: u32) -> String {
        match ty {
            T::Int => self.int(d),
            T::Bool => self.boolean(d),
            T::Float => self.float(d),
            T::Str => self.string(d),
            T::Vec(e) => self.list(ty, e, d),
            T::Opt(e) => self.option(e, d),
            T::Res(e) => match self.rng.below(100) {
                0..=59 => format!("ok({})", self.expr(e, d - 1)),
                60..=79 => format!("err({})", self.expr(&T::Str, d - 1)),
                _ => {
                    let option = T::Opt(e.clone());
                    if !self.types.has(&option) {
                        return format!("ok({})", self.expr(e, d - 1));
                    }
                    let why = self.expr(&T::Str, d - 1);
                    format!("ok_or({}, {why})", self.expr(&option, d - 1))
                }
            },
            T::Struct(s) => {
                let mut fields = self.types.structs[*s].clone();
                if self.rng.pct(20) {
                    fields.reverse();
                }
                let fields: Vec<String> = fields
                    .iter()
                    .map(|(f, t)| format!("{f}: {}", self.expr(t, d - 1)))
                    .collect();
                format!("S{s} {{ {} }}", fields.join(", "))
            }
            T::Enum(_) => {
                let variants = self.types.variants(ty);
                let (name, slots) = &variants[self.rng.below(variants.len())];
                if slots.is_empty() {
                    return name.clone();
                }
                let holds: Vec<String> = slots.iter().map(|t| self.expr(t, d - 1)).collect();
                held(name, &holds)
            }
            T::Map(..) | T::Arr(..) | T::Set(_) => self.leaf(ty),
            T::Tuple(parts) => {
                let parts: Vec<String> = parts.iter().map(|t| self.expr(t, d - 1)).collect();
                format!("({})", parts.join(", "))
            }
            T::Big => self.big(d),
            T::Char => match self.rng.below(100) {
                0..=59 => self.rng.pick(&CHARACTERS).to_string(),
                60..=79 => format!("to_char('a' + ({} & 15))", self.expr(&T::Int, d - 1)),
                80..=89 => {
                    let c = self.look(ty, d - 1);
                    format!("{}.to_upper()", c.trim_start_matches('&'))
                }
                _ => self.leaf(ty),
            },
        }
    }

    fn list(&mut self, ty: &T, e: &T, d: u32) -> String {
        if self.rng.pct(25) {
            return self.list_through(ty, e, d);
        }
        match self.rng.below(100) {
            0..=54 => {
                let items: Vec<String> = (0..self.rng.below(4))
                    .map(|_| self.expr(e, d - 1))
                    .collect();
                format!("[{}]", items.join(", "))
            }
            55..=64 => match self.place(ty) {
                Some(p) => {
                    let (from, to) = match self.rng.below(3) {
                        0 => ("0".to_string(), format!("len({p}) / 2")),
                        1 => (format!("len({p}) / 2"), format!("len({p})")),
                        _ => (format!("min(1, len({p}))"), format!("len({p})")),
                    };
                    self.apply("slice", &p, &[from, to])
                }
                None => self.leaf(ty),
            },
            65..=69 => format!("doubled({})", self.look(e, d - 1)),
            70..=74 => {
                let map = self.choose(|v| matches!(&v.ty, T::Map(k, _) if **k == *e));
                match map {
                    Some(m) if !self.small => {
                        self.read.insert(m.id);
                        self.apply("keys", &m.name, &[])
                    }
                    _ => self.leaf(ty),
                }
            }
            75..=79 => {
                let map = self.choose(|v| matches!(&v.ty, T::Map(_, x) if **x == *e));
                match map {
                    Some(m) if !self.small => {
                        self.read.insert(m.id);
                        self.apply("values", &m.name, &[])
                    }
                    _ => self.leaf(ty),
                }
            }
            80..=92 if *e == T::Str => {
                let text = self.look(&T::Str, d - 1);
                if self.rng.pct(30) {
                    let between = self.rng.pick(&["\",\"", "\"a\"", "\", \"", "\"\""]);
                    return self.apply("split", &text, &[between.to_string()]);
                }
                let f = self.rng.pick(&["words", "lines"]);
                self.apply(f, &text, &[])
            }
            80..=89 if *e == T::Char => {
                let text = self.look(&T::Str, d - 1);
                self.apply("chars", &text, &[])
            }
            80..=89 if *e == T::Int => {
                let text = self.look(&T::Str, d - 1);
                self.apply("codes", &text, &[])
            }
            _ => self.leaf(ty),
        }
    }

    fn option(&mut self, e: &T, d: u32) -> String {
        let list = T::Vec(Box::new(e.clone()));
        match self.rng.below(100) {
            0..=39 => format!("some({})", self.expr(e, d - 1)),
            40..=49 => "none".to_string(),
            50..=69 => match self.place(&list) {
                Some(p) => {
                    let f = self.rng.pick(&["first", "last"]);
                    self.apply(f, &p, &[])
                }
                None => format!("some({})", self.leaf(e)),
            },
            70..=84 if *e == T::Int => {
                let (whole, part) = (self.look(&T::Str, d - 1), self.look(&T::Str, 0));
                match self.rng.pct(30) {
                    true => {
                        let from = (self.rng.below(12) as i64 - 3).to_string();
                        self.apply("index_of_from", &whole, &[part, from])
                    }
                    false => self.apply("index_of", &whole, &[part]),
                }
            }
            85..=89 if *e == T::Int => format!("parse_i64({})", self.look(&T::Str, d - 1)),
            70..=79 if *e == T::Float => format!("parse_f64({})", self.look(&T::Str, d - 1)),
            _ => {
                let map = self.choose(|v| matches!(&v.ty, T::Map(_, x) if **x == *e));
                let Some(m) = map.filter(|_| !self.small) else {
                    return format!("some({})", self.leaf(e));
                };
                self.read.insert(m.id);
                let T::Map(k, _) = &m.ty else {
                    unreachable!("it is a map")
                };
                format!("get({}, {})", m.name, self.look(k, d - 1))
            }
        }
    }

    fn int(&mut self, d: u32) -> String {
        if self.rng.pct(10) {
            return self.int_through(d);
        }
        match self.rng.below(100) {
            0..=44 => {
                let ops = [
                    "+", "+", "+", "-", "-", "*", "*", "/", "%", "&", "|", "^", "<<", ">>",
                ];
                let op = self.rng.pick(&ops);
                let left = self.expr(&T::Int, d - 1);
                let divides = op == "/" || op == "%";
                let right = if divides && self.rng.pct(95) {
                    self.rng.pick(&DIVISORS).to_string()
                } else {
                    self.expr(&T::Int, d - 1)
                };
                format!("({left} {op} {right})")
            }
            45..=49 => format!(
                "({}{})",
                self.rng.pick(&["-", "!"]),
                self.expr(&T::Int, d - 1)
            ),
            50..=69 => {
                let ty = self.types.any(&mut self.rng);
                let i = self.types.number(&ty);
                format!("see{i}({})", self.look(&ty, d - 1))
            }
            70..=76 => {
                let ty = self.types.any(&mut self.rng);
                let i = self.types.number(&ty);
                format!("eat{i}({})", self.expr(&ty, d - 1))
            }
            77..=82 => {
                let v = self.choose(|v| v.ty.has_length());
                match v {
                    Some(v) => {
                        self.read.insert(v.id);
                        format!("len({})", v.name)
                    }
                    None => format!("len({})", self.expr(&T::Str, d - 1)),
                }
            }
            83..=84 => {
                let f = self.rng.pick(&["min", "max"]);
                let (a, b) = (self.expr(&T::Int, d - 1), self.expr(&T::Int, d - 1));
                format!("{f}({a}, {b})")
            }
            85 => {
                let x = self.expr(&T::Int, d - 1);
                // The lower bound comes first, or the program stops there.
                let (a, b) = (self.number(), self.number());
                format!("clamp({x}, min({a}, {b}), max({a}, {b}))")
            }
            86 => match self.place(&T::Str) {
                // A byte of a text, if there is one.
                Some(p) => format!("(if (len({p}) > 1) {{ {p}[1] }} else {{ 0 }})"),
                None => self.leaf(&T::Int),
            },
            87..=89 => format!("to_i64({} * 100.0)", self.expr(&T::Float, d - 1)),
            90..=92 => format!("abs({})", self.expr(&T::Int, d - 1)),
            _ => self.leaf(&T::Int),
        }
    }

    fn float(&mut self, d: u32) -> String {
        match self.rng.below(100) {
            0..=49 => {
                let op = self.rng.pick(&["+", "-", "*", "/"]);
                let (a, b) = (self.expr(&T::Float, d - 1), self.expr(&T::Float, d - 1));
                format!("({a} {op} {b})")
            }
            50..=59 => format!("(-{})", self.expr(&T::Float, d - 1)),
            60..=74 => format!("to_f64({})", self.expr(&T::Int, d - 1)),
            75..=89 => {
                let f = self
                    .rng
                    .pick(&["floor", "ceil", "round", "trunc", "abs", "sqrt"]);
                format!("{f}({})", self.expr(&T::Float, d - 1))
            }
            90..=93 => match self.place(&T::Float) {
                // A whole number stands for one with a point here.
                Some(p) => format!("({p} {} {})", self.rng.pick(&["+", "*"]), self.rng.below(9)),
                None => self.leaf(&T::Float),
            },
            _ => self.leaf(&T::Float),
        }
    }

    fn boolean(&mut self, d: u32) -> String {
        if self.rng.pct(10) {
            return self.boolean_through(d);
        }
        match self.rng.below(100) {
            0..=39 => {
                let ty = if self.rng.pct(20) { T::Float } else { T::Int };
                let op = self.rng.pick(&["==", "!=", "<", "<=", ">", ">="]);
                let (a, b) = (self.expr(&ty, d - 1), self.expr(&ty, d - 1));
                format!("({a} {op} {b})")
            }
            40..=54 => {
                // Values of any type, one of them in a variable so that its type is
                // plain to see.
                let ty = self.types.any(&mut self.rng);
                let Some(a) = self.place(&ty) else {
                    return self.leaf(&T::Bool);
                };
                let ops = ["==", "!=", "<", "<=", ">", ">="];
                let count = if self.types.has_order(&ty) { 6 } else { 2 };
                let op = self.rng.pick(&ops[..count]);
                let b = self
                    .place(&ty)
                    .unwrap_or_else(|| format!("mk{}(3)", self.types.number(&ty)));
                format!("({a} {op} {b})")
            }
            55..=69 => {
                let op = self.rng.pick(&["&&", "||"]);
                let a = self.expr(&T::Bool, d - 1);
                // What stands at the right may not run, so it takes nothing along.
                let before = self.moved.clone();
                let b = self.expr(&T::Bool, d - 1);
                self.moved.extend(before);
                format!("({a} {op} {b})")
            }
            70..=79 => format!("(!{})", self.expr(&T::Bool, d - 1)),
            80..=87 => {
                if self.rng.pct(20) {
                    let f = self.rng.pick(&["is_letter", "is_digit", "is_space"]);
                    let given = match self.rng.pct(50) {
                        true => self.look(&T::Str, d - 1),
                        false => self.expr(&T::Int, d - 1),
                    };
                    return format!("{f}({given})");
                }
                let f = self.rng.pick(&["starts_with", "ends_with", "contains"]);
                let (a, b) = (self.look(&T::Str, d - 1), self.look(&T::Str, 0));
                self.apply(f, &a, &[b])
            }
            88..=93 => {
                let ty = self.types.any(&mut self.rng);
                match self.place(&T::Vec(Box::new(ty.clone()))) {
                    Some(p) => {
                        let x = self.look(&ty, d - 1);
                        self.apply("contains", &p, &[x])
                    }
                    None => self.leaf(&T::Bool),
                }
            }
            _ => self.leaf(&T::Bool),
        }
    }

    fn string(&mut self, d: u32) -> String {
        match self.rng.below(100) {
            0..=29 => {
                let (a, b) = (self.look(&T::Str, d - 1), self.look(&T::Str, d - 1));
                format!(
                    "({} + {})",
                    a.trim_start_matches('&'),
                    b.trim_start_matches('&')
                )
            }
            30..=49 => {
                let ty = self.types.any(&mut self.rng);
                format!("to_string({})", self.shown(&ty, d - 1))
            }
            50..=69 => format!("format({})", self.template(d)),
            70..=79 => {
                let s = self.look(&T::Str, d - 1);
                if self.rng.pct(25) {
                    let f = self.rng.pick(&["pad_start", "pad_end"]);
                    let width = self.rng.below(12).to_string();
                    return self.apply(f, &s, &[width]);
                }
                let changes = ["trim", "to_upper", "to_lower", "trim_end", "trim_start"];
                let f = self.rng.pick(&changes);
                self.apply(f, &s, &[])
            }
            80..=84 => {
                let s = self.look(&T::Str, d - 1);
                let (a, b) = (self.rng.pick(&["\"a\"", "\"i\"", "\" \""]), self.text());
                format!("replace({s}, {a}, {b})")
            }
            85..=89 => {
                let list = T::Vec(Box::new(T::Str));
                match self.place(&list) {
                    Some(p) => format!("join({p}, \"-\")"),
                    None => self.leaf(&T::Str),
                }
            }
            90..=93 => format!("repeat({}, {})", self.look(&T::Str, 0), self.rng.below(4)),
            94..=96 => match self.place(&T::Str) {
                Some(p) => {
                    let part = [format!("len({p}) / 3"), format!("len({p})")];
                    self.apply("slice", &p, &part)
                }
                None => self.leaf(&T::Str),
            },
            _ => self.leaf(&T::Str),
        }
    }

    /// Something to write out. Its type must be plain to see, so what is no variable
    /// comes from a function.
    fn shown(&mut self, ty: &T, d: u32) -> String {
        let is_clear = matches!(ty, T::Int | T::Bool | T::Float | T::Str);
        if !is_clear && self.rng.pct(60) {
            if let Some(p) = self.place(ty) {
                return p;
            }
        }
        if is_clear {
            return self.expr(ty, d);
        }
        let i = self.types.number(ty);
        format!("pass{i}({})", self.expr(ty, d))
    }

    /// The arguments of `print` or `format`: a template and its values.
    fn template(&mut self, d: u32) -> String {
        let mut text = String::from("\"");
        let mut values = String::new();
        for _ in 0..1 + self.rng.below(3) {
            let ty = self.types.any(&mut self.rng);
            text += self.rng.pick(&["", " ", "a: ", "{{", "}}", "é", "\\t"]);
            text += match ty {
                T::Int => self
                    .rng
                    .pick(&["{}", "{}", "{:6}", "{:<6}", "{:06}", "{:x}", "{:?}"]),
                T::Float => self
                    .rng
                    .pick(&["{}", "{}", "{:.2}", "{:9.3}", "{:.0}", "{:<9}", "{:09.1}"]),
                T::Str => self.rng.pick(&["{}", "{}", "{:8}", "{:>8}"]),
                _ => self.rng.pick(&["{}", "{}", "{:?}", "{:12}"]),
            };
            values += ", ";
            values += &self.shown(&ty, d.saturating_sub(1));
        }
        format!("{text}\"{values}")
    }

    // ---- statements -------------------------------------------------------

    /// The statements of one block.
    fn block(&mut self, depth: u32, count: usize) -> String {
        self.scopes.push(Vec::new());
        let lines: Vec<String> = (0..count).map(|_| self.stmt(depth)).collect();
        self.scopes.pop();
        lines.join("\n")
    }

    fn stmt(&mut self, depth: u32) -> String {
        self.read.clear();
        if self.rng.pct(14) {
            return self.newer_stmt(depth);
        }
        match self.rng.below(100) {
            0..=24 => self.let_stmt(),
            25..=36 => self.assign().unwrap_or_else(|| self.let_stmt()),
            37..=51 => self.change().unwrap_or_else(|| self.let_stmt()),
            52..=59 => format!("print({});", self.template(2)),
            60..=62 => {
                let ty = self.types.any(&mut self.rng);
                let i = self.types.number(&ty);
                format!("show{i}({});", self.look(&ty, 2))
            }
            63..=64 => self.borrow(depth).unwrap_or_else(|| self.let_stmt()),
            65..=77 if depth > 0 => self.if_stmt(depth),
            78..=90 if depth > 0 => self.loop_stmt(depth),
            91..=96 if depth > 0 => self.match_stmt(depth),
            _ => self.question().unwrap_or_else(|| self.let_stmt()),
        }
    }

    /// Another name for a place, for a few statements.
    fn borrow(&mut self, depth: u32) -> Option<String> {
        let v = self.choose(|v| !matches!(v.ty, T::Arr(..)))?;
        let is_open = v.mutable || v.hold == Hold::Change;
        let hold = match is_open && self.rng.pct(70) {
            true => Hold::Change,
            false => Hold::Look,
        };
        let (mut path, mut ty) = (v.name.clone(), v.ty.clone());
        let fields = self.types.fields(&v.ty);
        if !fields.is_empty() && self.rng.pct(60) {
            let (f, t) = fields[self.rng.below(fields.len())].clone();
            (path, ty) = (format!("{path}.{f}"), t);
        } else if let (T::Vec(e), true) = (&v.ty, v.min_len > 0) {
            ty = (**e).clone();
            path = format!("{path}[{}]", self.index(v.min_len));
        }
        self.read.insert(v.id);
        let cond = self.expr(&T::Bool, 1);
        self.read.clear();
        let before = self.moved.clone();
        self.keep(&v, hold);
        // It counts as declared outside of any loop, so nothing makes it larger each round.
        let outer = std::mem::replace(&mut self.small, true);
        self.scopes.push(Vec::new());
        let name = self.fresh("w");
        self.declare(&name, &ty, hold, false, 0);
        let mark = if hold == Hold::Change { "&mut " } else { "&" };
        let mut lines = vec![format!("let {name} = {mark}{path};")];
        for _ in 0..1 + self.rng.below(2) {
            lines.push(self.stmt(depth.min(1).saturating_sub(1)));
        }
        if hold == Hold::Change {
            lines.push(format!("mod{}({name}, 3);", self.types.number(&ty)));
        }
        lines.push(format!("print(\"{{}}\", {name});"));
        self.scopes.pop();
        self.small = outer;
        self.let_go(&v, hold);
        self.moved.extend(before);
        Some(format!("if ({cond} || true) {{\n{}\n}}", lines.join("\n")))
    }

    fn let_stmt(&mut self) -> String {
        if self.rng.pct(12) {
            return self.array();
        }
        let ty = self.types.any(&mut self.rng);
        let mutable = self.rng.pct(65);
        let is_list = matches!(ty, T::Vec(_)) && self.rng.pct(60);
        let (value, min_len) = if let (T::Vec(e), true) = (&ty, is_list) {
            let count = 1 + self.rng.below(4);
            let items: Vec<String> = (0..count).map(|_| self.expr(e, 1)).collect();
            (format!("[{}]", items.join(", ")), count)
        } else {
            (self.expr(&ty, 3), 0)
        };
        let name = self.name_for(&ty);
        self.declare(&name, &ty, Hold::Own, mutable, min_len);
        format!(
            "let {}{name}: {} = {value};",
            if mutable { "mut " } else { "" },
            self.types.name(&ty)
        )
    }

    /// Fresh name, or (sometimes) one that is in use already.
    fn name_for(&mut self, _ty: &T) -> String {
        if self.rng.pct(8) {
            let counters: Vec<&String> = self.loops.iter().flatten().collect();
            let names: Vec<String> = self
                .scopes
                .iter()
                .flatten()
                .map(|v| v.name.clone())
                // `borrow` still needs the name of its place at the end.
                .filter(|n| !counters.contains(&n) && !n.starts_with('w'))
                .collect();
            if !names.is_empty() {
                return names[self.rng.below(names.len())].clone();
            }
        }
        self.fresh("v")
    }

    fn array(&mut self) -> String {
        let e = [T::Int, T::Float, T::Bool][self.rng.below(3)].clone();
        let len = [1, 2, 3, 5, 9, 33][self.rng.below(6)];
        let mutable = self.rng.pct(80);
        let value = if len <= 5 && self.rng.pct(60) {
            let items: Vec<String> = (0..len).map(|_| self.expr(&e, 2)).collect();
            format!("[{}]", items.join(", "))
        } else {
            format!("[{}; {len}]", self.expr(&e, 2))
        };
        let name = self.fresh("a");
        let ty = T::Arr(Box::new(e), len);
        self.declare(&name, &ty, Hold::Own, mutable, len);
        let mutable = if mutable { "mut " } else { "" };
        // Without a type it is a `vec`, which can do all that is done with an array here.
        match self.rng.pct(60) {
            true => format!("let {mutable}{name}: {} = {value};", self.types.name(&ty)),
            false => format!("let {mutable}{name} = {value};"),
        }
    }

    /// Whether assigning to a variable in a loop can make it larger every round.
    fn grows_here(&self, v: &Var) -> bool {
        v.loops < self.loops.len() || v.hold == Hold::Change
    }

    /// A new value for a variable, a field, an element or an entry of a map.
    fn assign(&mut self) -> Option<String> {
        let is_open = |v: &Var| v.mutable || v.hold == Hold::Change;
        if self.rng.pct(20) {
            return self.renew();
        }
        let v = self.choose(is_open)?;
        // Moving the variable away while a part of it is assigned to is an error.
        self.read.insert(v.id);
        let grows = self.grows_here(&v);
        let outer = std::mem::replace(&mut self.small, grows);
        let name = v.name.clone();
        let line = match &v.ty {
            T::Struct(_) | T::Tuple(_) if self.rng.pct(70) => {
                let fields = self.types.fields(&v.ty);
                let (f, t) = &fields[self.rng.below(fields.len())];
                match t {
                    T::Map(k, x) if self.rng.pct(70) => {
                        let value = self.expr(x, 2);
                        let key = self.look(k, 1);
                        format!("{name}.{f}[{}] = {value};", key.trim_start_matches('&'))
                    }
                    t => self.store(&format!("{name}.{f}"), t),
                }
            }
            T::Vec(e) | T::Arr(e, _) if v.min_len > 0 && self.rng.pct(80) => {
                let index = self.index(v.min_len);
                self.store(&format!("{name}[{index}]"), e)
            }
            T::Arr(..) => format!("print(len({name}));"),
            T::Map(k, x) if self.rng.pct(80) => {
                let value = self.expr(x, 2);
                format!(
                    "{name}[{}] = {value};",
                    self.look(k, 1).trim_start_matches('&')
                )
            }
            ty => {
                let ty = ty.clone();
                self.store(&name, &ty)
            }
        };
        self.small = outer;
        Some(line)
    }

    fn store(&mut self, place: &str, ty: &T) -> String {
        let op = match ty {
            T::Int => self
                .rng
                .pick(&["=", "=", "+=", "-=", "*=", "&=", "|=", "^="]),
            T::Float => self.rng.pick(&["=", "+=", "*="]),
            T::Str => self.rng.pick(&["=", "+=", "+="]),
            _ => "=",
        };
        format!("{place} {op} {};", self.expr(ty, 2))
    }

    /// Gives a variable away and puts something else in its place, which is allowed
    /// even in a loop.
    fn renew(&mut self) -> Option<String> {
        let v = self.choose(|v| v.mutable && v.hold == Hold::Own && !matches!(v.ty, T::Arr(..)))?;
        let i = self.types.number(&v.ty);
        let grows = self.grows_here(&v);
        let outer = std::mem::replace(&mut self.small, grows);
        self.hidden.push(v.id);
        let first = format!("print(eat{i}({}));", v.name);
        self.read.clear();
        let second = format!("{} = {};", v.name, self.expr(&v.ty, 1));
        self.hidden.pop();
        self.small = outer;
        Some(format!("{first}\n{second}"))
    }

    /// Changes a variable through a function that borrows it.
    fn change(&mut self) -> Option<String> {
        let is_open = |v: &Var| v.mutable || v.hold == Hold::Change;
        let mut v = self.choose(is_open)?;
        if self.rng.pct(40) {
            let lists = |v: &Var| is_open(v) && matches!(v.ty, T::Vec(_));
            v = self.choose(lists).unwrap_or(v);
        }
        let mut lent = match v.hold {
            Hold::Change => format!("{}{}", self.rng.pick(&["&mut ", ""]), v.name),
            _ => format!("&mut {}", v.name),
        };
        let fields = self.types.fields(&v.ty);
        if !fields.is_empty() && self.rng.pct(60) {
            // Only one of its fields.
            let (f, t) = fields[self.rng.below(fields.len())].clone();
            v.name = format!("{}.{f}", v.name);
            v.ty = t;
            v.min_len = 0;
            lent = format!("&mut {}", v.name);
        }
        self.hidden.push(v.id);
        let grows = self.grows_here(&v);
        let outer = std::mem::replace(&mut self.small, grows);
        let line = self.change_with(&v, &lent);
        self.small = outer;
        self.hidden.pop();
        Some(line)
    }

    fn change_with(&mut self, v: &Var, lent: &str) -> String {
        let list_of_numbers = matches!(&v.ty, T::Vec(e) | T::Arr(e, _) if **e == T::Int);
        if list_of_numbers && self.rng.pct(40) {
            return format!("fill({lent}, {});", self.expr(&T::Int, 1));
        }
        match (&v.ty, self.rng.below(100)) {
            (T::Arr(e, _), _) if **e != T::Float => format!("sort({lent});"),
            (T::Arr(..), _) => format!("reverse({lent});"),
            (T::Vec(e), 0..=24) => format!("push({lent}, {});", self.expr(e, 2)),
            (T::Vec(_), 25..=34) => format!("append({lent}, {});", self.expr(&v.ty, 1)),
            (T::Vec(_), 35..=39) => format!("reverse({lent});"),
            (T::Vec(e), 40..=47) if self.types.has_order(e) => format!("sort({lent});"),
            (T::Vec(e), 48..=54) => {
                format!("sort_by({lent}, less{});", self.types.number(e))
            }
            (T::Vec(e), 55..=62) => {
                let at = match v.min_len {
                    0 => 0,
                    n => self.rng.below(n + 1),
                };
                let x = self.expr(e, 1);
                self.apply("insert", lent, &[at.to_string(), x]) + ";"
            }
            (T::Vec(e), 63..=69) if v.min_len > 0 && self.loops.is_empty() => {
                self.shrink(v.id);
                let i = self.types.number(e);
                let f = self.rng.pick(&["remove", "swap_remove"]);
                let at = self.rng.below(v.min_len).to_string();
                format!("print(eat{i}({}));", self.apply(f, lent, &[at]))
            }
            (T::Vec(_), 78..=80) if v.min_len > 0 => {
                let (a, b) = (self.rng.below(v.min_len), self.rng.below(v.min_len));
                self.apply("swap", lent, &[a.to_string(), b.to_string()]) + ";"
            }
            (T::Vec(_), 81..=83) if self.loops.is_empty() => {
                self.shrink(v.id);
                let len = self.rng.below(5).to_string();
                self.apply("truncate", lent, &[len]) + ";"
            }
            (T::Vec(e), 84..=94) if self.loops.is_empty() => {
                self.shrink(v.id);
                let i = self.types.number(e);
                let place = lent.trim_start_matches("&mut ");
                format!("while let some(last) = pop(&mut {place}) {{\nshow{i}(last);\n}}")
            }
            (T::Vec(_), 70..=77) if self.loops.is_empty() => {
                self.shrink(v.id);
                format!("print(\"{{}}\", pop({lent}));")
            }
            (T::Str, 0..=19) => format!("push({lent}, {});", 32 + self.rng.below(90)),
            (T::Str, 20..=34) => format!("append({lent}, {});", self.look(&T::Str, 1)),
            (T::Str, 35..=39) => format!("print(\"{{}}\", pop({lent}));"),
            (T::Str, 40..=44) => format!("push_char({lent}, 9733);"),
            (T::Map(k, x), 0..=29) => {
                let key = self.expr(k, 1);
                format!("insert({lent}, {key}, {});", self.expr(x, 1))
            }
            (T::Map(k, _), 30..=49) => {
                format!("print(\"{{}}\", remove({lent}, {}));", self.look(k, 1))
            }
            (T::Map(..), 50..=54) => format!("clear({lent});"),
            (T::Map(k, x), 55..=69) => {
                let (key, other) = (self.look(k, 1), self.expr(x, 1));
                let map = lent.trim_start_matches("&mut ");
                format!("print(\"{{}}\", get_or({map}, {key}, {other}));")
            }
            _ => {
                let i = self.types.number(&v.ty);
                format!("mod{i}({lent}, {});", self.rng.below(20))
            }
        }
    }

    /// The list may be shorter from now on.
    fn shrink(&mut self, id: usize) {
        for v in self.scopes.iter_mut().flatten() {
            if v.id == id {
                v.min_len = 0;
            }
        }
    }

    /// A block of its own inside of a statement, which may leave the loop or the
    /// function at its end.
    fn branch(&mut self, depth: u32) -> String {
        self.scopes.push(Vec::new());
        let mut lines: Vec<String> = (0..1 + self.rng.below(3))
            .map(|_| self.stmt(depth))
            .collect();
        self.read.clear();
        if self.rng.below(200) == 0 {
            // The program may end here.
            let cond = self.expr(&T::Bool, 2);
            lines.push(match self.rng.below(3) {
                0 => format!("if ({cond}) {{ panic(\"on purpose\"); }}"),
                1 => format!("if ({cond}) {{ exit(3); }}"),
                _ => format!("assert({cond}, \"not {{}}\", {});", self.rng.below(9)),
            });
            self.read.clear();
        }
        match self.rng.below(100) {
            0..=7 => {
                let ret = self.ret.clone();
                lines.push(format!("return {};", self.expr(&ret, 2)));
            }
            8..=12 if !self.labels.is_empty() => {
                // Out of several loops at once.
                let (label, depth) = self.labels[self.rng.below(self.labels.len())].clone();
                if self.rng.pct(50) {
                    lines.push(format!("break '{label};"));
                } else {
                    if let Some(c) = &self.loops[depth] {
                        lines.push(format!("{c} += 1;"));
                    }
                    lines.push(format!("continue '{label};"));
                }
            }
            8..=17 => match self.loops.last() {
                Some(_) if self.rng.pct(50) => lines.push("break;".to_string()),
                Some(counter) => {
                    if let Some(c) = counter {
                        lines.push(format!("{c} += 1;"));
                    }
                    lines.push("continue;".to_string());
                }
                None => {}
            },
            _ => {}
        }
        self.scopes.pop();
        lines.join("\n")
    }

    fn if_stmt(&mut self, depth: u32) -> String {
        let cond = self.expr(&T::Bool, 2);
        let before = self.moved.clone();
        let then = self.branch(depth - 1);
        let mut after = self.moved.clone();
        let mut out = format!("if ({cond}) {{\n{then}\n}}");
        self.moved = before.clone();
        if self.rng.pct(25) {
            self.read.clear();
            let cond = self.expr(&T::Bool, 2);
            let entered = self.moved.clone();
            let block = self.branch(depth - 1);
            after.extend(std::mem::replace(&mut self.moved, entered));
            out += &format!(" else if ({cond}) {{\n{block}\n}}");
        }
        if self.rng.pct(50) {
            let block = self.branch(depth - 1);
            out += &format!(" else {{\n{block}\n}}");
        }
        self.moved.extend(after);
        out
    }

    fn match_stmt(&mut self, depth: u32) -> String {
        if self.rng.pct(30) {
            return self.match_number(depth);
        }
        let Some(v) = self.choose(|v| v.ty.has_variants()) else {
            return self.match_number(depth);
        };
        let (head, hold) = self.subject(&v);
        let first = self.next_id;
        if self.rng.pct(25) {
            // Only one of the variants.
            let variants = self.types.variants(&v.ty);
            let (name, slots) = &variants[self.rng.below(variants.len())];
            let before = self.moved.clone();
            self.scopes.push(Vec::new());
            let names: Vec<String> = slots
                .iter()
                .map(|slot| {
                    let name = self.fresh("b");
                    self.declare(&name, slot, hold, false, 0);
                    name
                })
                .collect();
            let pattern = match names.is_empty() {
                true => name.clone(),
                false => held(name, &names),
            };
            self.keep(&v, hold);
            let renewed = self.replaced(&v, hold);
            let then = renewed.clone().unwrap_or_default() + &self.branch(depth - 1);
            self.scopes.pop();
            let is_free = renewed.is_none() && !self.moved_since(first);
            let after = std::mem::replace(&mut self.moved, before);
            let other = self.branch(depth - 1);
            self.let_go(&v, hold);
            self.moved.extend(after);
            if hold == Hold::Own && is_free {
                self.moved.remove(&v.id);
            }
            return format!("if let {pattern} = {head} {{\n{then}\n}} else {{\n{other}\n}}");
        }
        // What a `match` looks into must stay as it is.
        self.keep(&v, hold);
        let mut is_renewed = false;
        let arms = self.arms(&v.ty, hold, |g| {
            let renewed = g.replaced(&v, hold);
            is_renewed |= renewed.is_some();
            format!(
                "{{\n{}{}\n}}",
                renewed.unwrap_or_default(),
                g.branch(depth - 1)
            )
        });
        self.let_go(&v, hold);
        if hold == Hold::Own && !is_renewed && !self.moved_since(first) {
            self.moved.remove(&v.id);
        }
        format!("match {head} {{\n{arms}}}")
    }

    /// A `match` over whole numbers with ranges and several values in an arm.
    fn match_number(&mut self, depth: u32) -> String {
        // Now and then over a text, with a constant if there is one.
        let texts = ["\"hi\"", "\"\" | 'x'", "_"].map(str::to_string);
        let numbers = ["0", "1 | 3 | -5", "4..=9", "_"].map(str::to_string);
        if self.types.has(&T::Char) && self.rng.pct(30) {
            let head = self.expr(&T::Char, 2);
            let before = self.moved.clone();
            let mut after = before.clone();
            let mut out = format!("match ({head}) {{\n");
            for pattern in ["'a' | 'é'", "'b'..='m'", "c if c - 'a' > 20", "_"] {
                self.moved = before.clone();
                out += &format!("{pattern} => {{\n{}\n}}\n", self.branch(depth - 1));
                after.extend(std::mem::take(&mut self.moved));
            }
            self.moved = after;
            return out + "}";
        }
        let (value, mut patterns) = match self.rng.pct(30) {
            true => (self.expr(&T::Str, 2), texts.to_vec()),
            false => {
                let value = self.expr(&T::Int, 2);
                (format!("({value} % 16)"), numbers.to_vec())
            }
        };
        let of = if value.ends_with("% 16)") {
            T::Int
        } else {
            T::Str
        };
        if let Some(name) = self.constant(&of) {
            patterns.insert(1, name);
        }
        let before = self.moved.clone();
        let mut after = before.clone();
        let mut out = format!("match ({value}) {{\n");
        for pattern in patterns {
            self.moved = before.clone();
            out += &format!("{pattern} => {{\n{}\n}}\n", self.branch(depth - 1));
            after.extend(std::mem::take(&mut self.moved));
        }
        self.moved = after;
        out + "}"
    }

    fn loop_stmt(&mut self, depth: u32) -> String {
        if !self.rng.pct(35) {
            return self.plain_loop(depth);
        }
        let label = self.fresh("l");
        self.labels.push((label.clone(), self.loops.len()));
        let stmt = self.plain_loop(depth);
        self.labels.pop();
        // A loop that counts has its variable before it.
        let first = ["\nwhile (", "\nloop {"].map(|l| stmt.find(l));
        match first.into_iter().flatten().min() {
            Some(at) if stmt.starts_with("let mut c") => {
                format!("{}\n'{label}: {}", &stmt[..at], &stmt[at + 1..])
            }
            _ => format!("'{label}: {stmt}"),
        }
    }

    fn plain_loop(&mut self, depth: u32) -> String {
        let before = self.moved.clone();
        let out = match self.rng.below(100) {
            0..=24 => self.while_loop(depth),
            25..=54 => {
                let from = self.rng.below(4);
                let to = match self.rng.pct(30) {
                    true => format!("({} & 7)", self.expr(&T::Int, 1)),
                    false => (1 + self.rng.below(6)).to_string(),
                };
                let name = self.fresh("i");
                self.loops.push(None);
                self.scopes.push(Vec::new());
                self.declare(&name, &T::Int, Hold::Look, false, 0);
                let body = self.branch(depth - 1);
                self.scopes.pop();
                self.loops.pop();
                let dots = self.rng.pick(&["..", "..", "..="]);
                format!("for {name} in {from}{dots}{to} {{\n{body}\n}}")
            }
            _ => self.for_each(depth),
        };
        self.moved.extend(before);
        out
    }

    fn while_loop(&mut self, depth: u32) -> String {
        let counter = self.fresh("c");
        let limit = 1 + self.rng.below(5);
        self.declare(&counter, &T::Int, Hold::Look, false, 0);
        self.loops.push(Some(counter.clone()));
        let body = self.branch(depth - 1);
        self.loops.pop();
        // What ends the body for sure leaves no way to what would follow it.
        let leaves = body.lines().last().is_some_and(|l| {
            let jumps = ["return ", "break;", "break '", "continue;", "continue '"];
            jumps.iter().any(|j| l.starts_with(j))
        });
        let count = match leaves {
            true => String::new(),
            false => format!("{counter} += 1;\n"),
        };
        if self.rng.pct(30) {
            let head = format!("if ({counter} >= {limit}) {{ break; }}");
            return format!("let mut {counter} = 0;\nloop {{\n{head}\n{body}\n{count}}}");
        }
        format!("let mut {counter} = 0;\nwhile ({counter} < {limit}) {{\n{body}\n{count}}}")
    }

    /// A loop over a list in a field, while which the other fields may change.
    fn for_field(&mut self, depth: u32) -> Option<String> {
        let structs = self.types.structs.clone();
        let is_list = |t: &T| matches!(t, T::Vec(_));
        let has_list =
            |v: &Var| matches!(v.ty, T::Struct(s) if structs[s].iter().any(|(_, t)| is_list(t)));
        let v = self.choose(has_list)?;
        let T::Struct(s) = v.ty else { return None };
        let lists: Vec<usize> = (0..structs[s].len())
            .filter(|&i| is_list(&structs[s][i].1))
            .collect();
        let at = lists[self.rng.below(lists.len())];
        let (field, list) = &structs[s][at];
        let element = list.element().expect("a list");
        let is_open = v.mutable || v.hold == Hold::Change;
        let (hold, mark) = match is_open && self.rng.pct(35) {
            true => (Hold::Change, "&mut "),
            false => (Hold::Look, self.rng.pick(&["", "&"])),
        };
        self.read.insert(v.id);
        self.keep(&v, hold);
        self.loops.push(None);
        self.scopes.push(Vec::new());
        let name = self.fresh("x");
        self.declare(&name, element, hold, false, 0);
        let other = self.rng.below(structs[s].len());
        let mut body = String::new();
        if is_open && other != at {
            let (f, t) = &structs[s][other];
            let outer = std::mem::replace(&mut self.small, true);
            body = self.store(&format!("{}.{f}", v.name), t) + "\n";
            self.small = outer;
        }
        body += &self.branch(depth - 1);
        self.scopes.pop();
        self.loops.pop();
        self.let_go(&v, hold);
        Some(format!(
            "for {name} in {mark}{}.{field} {{\n{body}\n}}",
            v.name
        ))
    }

    fn for_each(&mut self, depth: u32) -> String {
        if self.rng.pct(30) {
            if let Some(over_a_field) = self.for_field(depth) {
                return over_a_field;
            }
        }
        let many = |v: &Var| v.ty.has_length() && !(v.ty == T::Str && v.hold == Hold::Change);
        let Some(v) = self.choose(many) else {
            return self.while_loop(depth);
        };
        let is_map = matches!(v.ty, T::Map(..));
        let (head, hold) = if is_map || matches!(v.ty, T::Str | T::Set(_)) {
            self.read.insert(v.id);
            (v.name.clone(), Hold::Look)
        } else if v.ty.element().is_some_and(|e| self.types.is_owned(e)) {
            self.subject(&v)
        } else {
            self.read.insert(v.id);
            (v.name.clone(), Hold::Look)
        };
        let types = match &v.ty {
            T::Map(k, x) => vec![(**k).clone(), (**x).clone()],
            T::Str => vec![T::Int, T::Int],
            T::Set(e) => vec![T::Int, (**e).clone()],
            other => vec![T::Int, other.element().expect("a list").clone()],
        };
        // What the loop goes over must stay as it is.
        let first = self.next_id;
        self.keep(&v, hold);
        self.loops.push(None);
        self.scopes.push(Vec::new());
        let mut head = head;
        let mut taken_apart = String::new();
        let shown = if self.rng.pct(40) {
            let first = self.bind(&types[0], Hold::Look);
            format!("{first}, {}", self.bind(&types[1], hold))
        } else if is_map {
            let [key, value] = [0, 1].map(|i| self.bind(&types[i], Hold::Look));
            let mut entry = format!("({key}, {value})");
            if self.rng.pct(50) {
                let name = self.fresh("x");
                taken_apart = format!("let {entry} = {name};\n");
                entry = name;
            }
            if self.rng.pct(50) {
                let i = self.fresh("i");
                self.declare(&i, &T::Int, Hold::Look, false, 0);
                head += ".iter().enumerate()";
                entry = format!("({i}, {entry})");
            }
            entry
        } else {
            self.bind(&types[1], hold)
        };
        let renewed = self.replaced(&v, hold);
        let is_renewed = renewed.is_some();
        let body = taken_apart + &renewed.unwrap_or_default() + &self.branch(depth - 1);
        self.scopes.pop();
        self.loops.pop();
        self.let_go(&v, hold);
        if hold == Hold::Own && !is_renewed && !self.moved_since(first) {
            self.moved.remove(&v.id);
        }
        format!("for {shown} in {head} {{\n{body}\n}}")
    }

    /// `let x = value?;`, where the function can pass on what went wrong.
    fn question(&mut self) -> Option<String> {
        let ty = self.types.any(&mut self.rng);
        let whole = match &self.ret {
            T::Opt(_) => T::Opt(Box::new(ty.clone())),
            T::Res(_) => T::Res(Box::new(ty.clone())),
            _ => return None,
        };
        let value = match self.call(&whole, 2) {
            Some(call) => call,
            None if whole == self.ret => {
                let i = self.types.number(&whole);
                format!("pass{i}({})", self.expr(&whole, 2))
            }
            None => return None,
        };
        let name = self.fresh("v");
        let mutable = self.rng.pct(50);
        self.declare(&name, &ty, Hold::Own, mutable, 0);
        let mutable = if mutable { "mut " } else { "" };
        Some(format!(
            "let {mutable}{name}: {} = {value}?;",
            self.types.name(&ty)
        ))
    }

    // ---- functions --------------------------------------------------------

    fn start(&mut self, params: &[(String, Param)]) {
        self.scopes = vec![Vec::new()];
        self.moved.clear();
        self.read.clear();
        for (name, p) in params {
            self.declare(name, &p.ty, p.hold, false, 0);
        }
        self.scopes.push(Vec::new());
    }

    fn header(&self, name: &str, params: &[(String, Param)], ret: &T) -> String {
        let params: Vec<String> = params
            .iter()
            .map(|(n, p)| {
                let borrow = match p.hold {
                    Hold::Own => "",
                    Hold::Look => "&",
                    Hold::Change => "&mut ",
                };
                format!("{n}: {borrow}{}", self.types.name(&p.ty))
            })
            .collect();
        let ret = self.types.name(ret);
        format!("fn {name}({}) -> {ret} uses io {{\n", params.join(", "))
    }

    fn function(&mut self, i: usize) {
        let params: Vec<(String, Param)> = (0..self.rng.below(6))
            .map(|k| {
                let ty = self.types.any(&mut self.rng);
                let hold = match self.rng.below(100) {
                    0..=59 => Hold::Own,
                    60..=84 => Hold::Look,
                    _ => Hold::Change,
                };
                (format!("p{k}"), Param { ty, hold })
            })
            .collect();
        let mut ret = self.types.any(&mut self.rng);
        if self.rng.pct(35) {
            ret = self.types.fallible(&mut self.rng).unwrap_or(ret);
        }
        self.ret = ret.clone();
        self.start(&params);
        let count = 3 + self.rng.below(8);
        let mut lines: Vec<String> = (0..count).map(|_| self.stmt(2)).collect();
        self.read.clear();
        let last = self.expr(&ret, 3);
        lines.push(if self.rng.pct(50) {
            format!("return {last};")
        } else {
            last
        });
        let name = format!("f{i}");
        let head = self.header(&name, &params, &ret);
        self.out += &format!("{head}{}\n}}\n\n", lines.join("\n"));
        self.functions.push(Function {
            name,
            params: params.into_iter().map(|(_, p)| p).collect(),
            ret,
        });
    }

    /// A function that counts one parameter down to zero by returning a call of
    /// itself, and hands on something it adds to. The counter is cut off at 40 so no
    /// run is deep.
    fn tail_function(&mut self, i: usize) {
        let own = |ty: T| Param {
            ty,
            hold: Hold::Own,
        };
        let ret = self.types.any(&mut self.rng);
        let mut params = vec![
            ("p0".to_string(), own(ret.clone())),
            ("p1".to_string(), own(T::Int)),
            ("p2".to_string(), own(T::Int)),
        ];
        let at = self.rng.below(3);
        params.swap(0, at);
        let name = format!("r{i}");
        let k = self.types.number(&ret);
        self.ret = ret.clone();
        self.start(&params);
        let id = self.scopes[0].iter().find(|v| v.name == "p0").map(|v| v.id);
        self.hidden.extend(id);
        let note = match self.rng.pct(40) {
            true => format!("print({});\n", self.expr(&T::Int, 2)),
            false => String::new(),
        };
        let step = self.expr(&T::Int, 2);
        self.hidden.clear();
        let args: Vec<String> = params
            .iter()
            .map(|(n, _)| match n.as_str() {
                "p0" => "acc".to_string(),
                "p1" => "p1 - 1".to_string(),
                _ => step.clone(),
            })
            .collect();
        let head = self.header(&name, &params, &ret);
        self.out += &format!(
            "{head}if p1 <= 0 || p1 > 40 {{\nreturn p0;\n}}\n{note}let mut acc = p0;\n\
             mod{k}(&mut acc, p1);\nreturn {name}({});\n}}\n\n",
            args.join(", ")
        );
        self.functions.push(Function {
            name,
            params: params.into_iter().map(|(_, p)| p).collect(),
            ret,
        });
    }

    fn pure(&mut self) {
        let numbers = [T::Int, T::Int, T::Bool, T::Float];
        let params: Vec<T> = (0..self.rng.below(4))
            .map(|_| numbers[self.rng.below(4)].clone())
            .collect();
        let ret = numbers[self.rng.below(4)].clone();
        let named: Vec<(String, Param)> = params
            .iter()
            .enumerate()
            .map(|(k, ty)| {
                let param = Param {
                    ty: ty.clone(),
                    hold: Hold::Own,
                };
                (format!("p{k}"), param)
            })
            .collect();
        self.start(&named);
        let value = self.arithmetic(&ret, 3);
        let name = format!("h{}", self.pures.len());
        let head = self.header(&name, &named, &ret).replace(" uses io", "");
        self.out += &format!("{head}return {value};\n}}\n\n");
        self.pures.push(Pure { name, params, ret });
    }

    /// An expression over nothing but numbers.
    fn arithmetic(&mut self, ty: &T, d: u32) -> String {
        if d == 0 || self.rng.pct(20) {
            return self.leaf(ty);
        }
        if self.rng.pct(12) {
            if let Some(i) = (0..self.pures.len()).find(|&i| self.pures[i].ret == *ty) {
                let params = self.pures[i].params.clone();
                let args: Vec<String> = params.iter().map(|t| self.arithmetic(t, d - 1)).collect();
                return format!("{}({})", self.pures[i].name, args.join(", "));
            }
        }
        match ty {
            T::Bool => match self.rng.below(100) {
                0..=59 => {
                    let of = [T::Int, T::Float][self.rng.below(2)].clone();
                    let op = self.rng.pick(&["==", "!=", "<", "<=", ">", ">="]);
                    let (a, b) = (self.arithmetic(&of, d - 1), self.arithmetic(&of, d - 1));
                    format!("({a} {op} {b})")
                }
                60..=84 => {
                    let op = self.rng.pick(&["&&", "||"]);
                    let (a, b) = (self.arithmetic(ty, d - 1), self.arithmetic(ty, d - 1));
                    format!("({a} {op} {b})")
                }
                _ => format!("(!{})", self.arithmetic(ty, d - 1)),
            },
            _ => {
                let ops: &[&str] = match ty {
                    T::Float => &["+", "-", "*", "/"],
                    _ => &["+", "+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>"],
                };
                let op = self.rng.pick(ops);
                let a = self.arithmetic(ty, d - 1);
                let b = if op == "%" || op == "/" && *ty == T::Int {
                    self.rng.pick(&DIVISORS).to_string()
                } else {
                    self.arithmetic(ty, d - 1)
                };
                format!("({a} {op} {b})")
            }
        }
    }

    /// One part of `main`: it calls a function and shows what comes back.
    fn part(&mut self, i: usize) {
        self.start(&[]);
        self.ret = T::Int;
        let params = self.functions[i].params.clone();
        let mut lines = Vec::new();
        let mut args = Vec::new();
        let mut later = Vec::new();
        for p in &params {
            let k = self.types.number(&p.ty);
            if p.hold == Hold::Change {
                let name = self.fresh("m");
                let n = self.rng.below(9);
                lines.push(format!("let mut {name} = mk{k}({n});"));
                args.push(format!("&mut {name}"));
                later.push(format!("print(\"{{}}\", {name});"));
            } else {
                let value = self.expr(&p.ty, 1);
                args.push(value);
            }
        }
        let name = self.functions[i].name.clone();
        lines.push(format!("let answer = {name}({});", args.join(", ")));
        lines.push("print(\"{}\", answer);".to_string());
        lines.extend(later);
        self.out += &format!("fn part{i}() uses io {{\n{}\n}}\n\n", lines.join("\n"));
    }
}
