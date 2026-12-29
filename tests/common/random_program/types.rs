//! The types of a random program, and the functions every one of them gets.

use super::Rng;

#[derive(Clone, PartialEq, Debug)]
pub enum T {
    Int,
    Bool,
    Float,
    Str,
    Vec(Box<T>),
    /// Only ever the type of a local variable.
    Arr(Box<T>, usize),
    Opt(Box<T>),
    /// `result<T, string>`
    Res(Box<T>),
    Map(Box<T>, Box<T>),
    Set(Box<T>),
    Tuple(Vec<T>),
    /// A whole number of any size.
    Big,
    Char,
    Struct(usize),
    Enum(usize),
}

impl T {
    /// The type of the elements of a list.
    pub fn element(&self) -> Option<&T> {
        match self {
            T::Vec(e) | T::Arr(e, _) => Some(e),
            _ => None,
        }
    }

    pub fn has_length(&self) -> bool {
        matches!(
            self,
            T::Vec(_) | T::Arr(..) | T::Str | T::Map(..) | T::Set(_)
        )
    }

    pub fn has_variants(&self) -> bool {
        matches!(self, T::Opt(_) | T::Res(_) | T::Enum(_))
    }
}

type Members = Vec<(String, T)>;

pub struct Types {
    pub structs: Vec<Members>,
    /// The variants of each enum with what they hold.
    pub enums: Vec<Vec<(String, Vec<T>)>>,
    /// Every type a value of the program can have, parts before wholes. The position
    /// is the number in the names of its functions.
    all: Vec<T>,
}

/// Functions over lists of numbers, and generic ones.
const HELPERS: &str = "\
fn fill(a: &mut [i64], v: i64) {
    for i in 0..len(a) {
        a[i] = v + i;
    }
}

fn either<T>(a: T, b: T, first: bool) -> T {
    if first {
        return a;
    }
    return b;
}

fn doubled<T>(x: &T) -> vec<T> {
    return [clone(x), clone(x)];
}

";

/// A variant with values or patterns for what it holds.
pub fn held(name: &str, values: &[String]) -> String {
    if values.is_empty() {
        return name.to_string();
    }
    if !name.contains("::N") {
        return format!("{name}({})", values.join(", "));
    }
    let named = values.iter().enumerate();
    let named: Vec<String> = named.map(|(i, v)| format!("a{i}: {v}")).collect();
    format!("{name} {{ {} }}", named.join(", "))
}

impl Types {
    pub fn random(rng: &mut Rng) -> Types {
        let mut types = Types {
            structs: Vec::new(),
            enums: Vec::new(),
            all: vec![T::Int, T::Bool, T::Float, T::Str],
        };
        if rng.pct(30) {
            types.all.push(T::Big);
        }
        if rng.pct(40) {
            types.all.push(T::Char);
        }
        for _ in 0..2 + rng.below(3) {
            types.compose(rng);
        }
        for _ in 0..1 + rng.below(2) {
            let count = 1 + rng.below(4);
            let fields = (0..count)
                .map(|i| (format!("a{i}"), types.any(rng)))
                .collect();
            types.structs.push(fields);
            types.all.push(T::Struct(types.structs.len() - 1));
        }
        for _ in 0..1 + rng.below(2) {
            let e = types.enums.len();
            let count = 1 + rng.below(4);
            let mut variants: Vec<(String, Vec<T>)> = (0..count)
                .map(|i| {
                    let slots: Vec<T> = (0..rng.below(3)).map(|_| types.any(rng)).collect();
                    // The values of an `N` have names.
                    let kind = if rng.pct(30) { "N" } else { "V" };
                    let kind = if slots.is_empty() { "V" } else { kind };
                    (format!("E{e}::{kind}{i}"), slots)
                })
                .collect();
            if rng.pct(40) {
                // The first variant is where a value that holds others of its own
                // type comes to an end.
                variants[0].1.clear();
                let mut slots = vec![T::Enum(e)];
                if rng.pct(60) {
                    slots.push(types.any(rng));
                }
                if rng.pct(40) {
                    slots.push(T::Enum(e));
                }
                variants.push((format!("E{e}::More"), slots));
            }
            types.enums.push(variants);
            types.all.push(T::Enum(e));
        }
        for _ in 0..2 + rng.below(4) {
            types.compose(rng);
        }
        types
    }

    /// Adds a type made of those there are.
    fn compose(&mut self, rng: &mut Rng) {
        let part = Box::new(self.any(rng));
        let new = match rng.below(100) {
            0..=39 => T::Vec(part),
            40..=54 => T::Opt(part),
            55..=61 => T::Res(part),
            62..=79 => {
                let more = (0..1 + rng.below(3)).map(|_| self.any(rng));
                T::Tuple(std::iter::once(*part).chain(more).collect())
            }
            _ => {
                let keys: Vec<T> = self
                    .all
                    .iter()
                    .filter(|t| self.has_order(t))
                    .cloned()
                    .collect();
                let key = Box::new(keys[rng.below(keys.len())].clone());
                match rng.pct(30) {
                    true => T::Set(key),
                    false => T::Map(key, part),
                }
            }
        };
        if !self.all.contains(&new) {
            self.all.push(new);
        }
    }

    /// One of the types, simple ones more often.
    pub fn any(&self, rng: &mut Rng) -> T {
        if rng.pct(35) {
            return [T::Int, T::Int, T::Str, T::Str, T::Bool, T::Float][rng.below(6)].clone();
        }
        self.all[rng.below(self.all.len())].clone()
    }

    /// An `option` or a `result`, if there is one.
    pub fn fallible(&self, rng: &mut Rng) -> Option<T> {
        let is = |t: &&T| matches!(t, T::Opt(_) | T::Res(_));
        let all: Vec<&T> = self.all.iter().filter(is).collect();
        (!all.is_empty()).then(|| all[rng.below(all.len())].clone())
    }

    /// Whether the program has the functions of this type.
    pub fn has(&self, ty: &T) -> bool {
        self.all.contains(ty)
    }

    pub fn number(&self, ty: &T) -> usize {
        self.all
            .iter()
            .position(|t| t == ty)
            .unwrap_or_else(|| panic!("no functions for {ty:?}"))
    }

    pub fn name(&self, ty: &T) -> String {
        match ty {
            T::Int => "i64".to_string(),
            T::Bool => "bool".to_string(),
            T::Float => "f64".to_string(),
            T::Str => "string".to_string(),
            T::Vec(e) => format!("vec<{}>", self.name(e)),
            T::Arr(e, n) => format!("[{}; {n}]", self.name(e)),
            T::Opt(e) => format!("option<{}>", self.name(e)),
            T::Res(e) => format!("result<{}, string>", self.name(e)),
            T::Map(k, v) => format!("map<{}, {}>", self.name(k), self.name(v)),
            T::Set(e) => format!("set<{}>", self.name(e)),
            T::Tuple(parts) => {
                let names: Vec<String> = parts.iter().map(|t| self.name(t)).collect();
                format!("({})", names.join(", "))
            }
            T::Big => "big".to_string(),
            T::Char => "char".to_string(),
            T::Struct(i) => format!("S{i}"),
            T::Enum(i) => format!("E{i}"),
        }
    }

    /// The parts of a value that are read by a name after a point.
    pub fn fields(&self, ty: &T) -> Members {
        match ty {
            T::Struct(s) => self.structs[*s].clone(),
            T::Tuple(parts) => {
                let parts = parts.iter().enumerate();
                parts.map(|(i, t)| (i.to_string(), t.clone())).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The variants of a type and what they hold, by the names a pattern uses.
    pub fn variants(&self, ty: &T) -> Vec<(String, Vec<T>)> {
        match ty {
            T::Opt(e) => vec![
                ("some".to_string(), vec![(**e).clone()]),
                ("none".to_string(), Vec::new()),
            ],
            T::Res(e) => vec![
                ("ok".to_string(), vec![(**e).clone()]),
                ("err".to_string(), vec![T::Str]),
            ],
            T::Enum(i) => self.enums[*i].clone(),
            _ => Vec::new(),
        }
    }

    /// The types of the parts of a value, without those it holds of its own type.
    fn parts(&self, ty: &T) -> Vec<T> {
        match ty {
            T::Struct(i) => self.structs[*i].iter().map(|(_, t)| t.clone()).collect(),
            T::Vec(e) | T::Arr(e, _) => vec![(**e).clone()],
            T::Map(k, v) => vec![(**k).clone(), (**v).clone()],
            T::Set(e) => vec![(**e).clone()],
            T::Tuple(parts) => parts.clone(),
            _ => {
                let slots = self.variants(ty).into_iter().flat_map(|(_, slots)| slots);
                slots.filter(|t| t != ty).collect()
            }
        }
    }

    fn any_part(&self, ty: &T, is: &dyn Fn(&T) -> bool) -> bool {
        is(ty) || self.parts(ty).iter().any(|t| self.any_part(t, is))
    }

    fn holds_itself(&self, ty: &T) -> bool {
        self.variants(ty)
            .iter()
            .any(|(_, slots)| slots.contains(ty))
    }

    /// Whether a value has to be freed.
    pub fn is_owned(&self, ty: &T) -> bool {
        self.any_part(ty, &|t| {
            matches!(t, T::Str | T::Vec(_) | T::Map(..) | T::Set(_) | T::Big)
                || self.holds_itself(t)
        })
    }

    /// Whether a value has no fixed size.
    pub fn can_grow(&self, ty: &T) -> bool {
        self.is_owned(ty)
    }

    /// Whether any two values are in an order, which numbers that are none and maps
    /// have no part in.
    pub fn has_order(&self, ty: &T) -> bool {
        !self.any_part(ty, &|t| matches!(t, T::Float | T::Map(..) | T::Set(_)))
    }

    /// The declarations, and the functions of every type.
    pub fn source(&self) -> String {
        let mut out = String::new();
        for (i, fields) in self.structs.iter().enumerate() {
            out += &format!("struct S{i} {{\n");
            for (f, t) in fields {
                out += &format!("{f}: {},\n", self.name(t));
            }
            out += "}\n\n";
        }
        for (i, variants) in self.enums.iter().enumerate() {
            out += &format!("enum E{i} {{\n");
            for (name, slots) in variants {
                let slots: Vec<String> = slots.iter().map(|t| self.name(t)).collect();
                let whole = held(name, &slots);
                let short = whole
                    .split_once("::")
                    .map_or(whole.as_str(), |(_, short)| short);
                out += &format!("{short},\n");
            }
            out += "}\n\n";
        }
        out += HELPERS;
        for (i, ty) in self.all.iter().enumerate() {
            let name = self.name(ty);
            let make = self.make(ty);
            let see = self.see(ty, "x");
            let change = self.change(ty);
            out += &format!(
                "fn mk{i}(n: i64) -> {name} {{\n{make}\n}}\n\n\
                 fn see{i}(x: &{name}) -> i64 {{\n{see}\n}}\n\n\
                 fn eat{i}(x: {name}) -> i64 {{\nsee{i}(x) + 1\n}}\n\n\
                 fn mod{i}(x: &mut {name}, n: i64) {{\n{change}\n}}\n\n\
                 fn show{i}(x: &{name}) uses io {{\nprint(\"{{}}\", x);\n}}\n\n\
                 fn pass{i}(x: {name}) -> {name} {{\nx\n}}\n\n\
                 fn less{i}(a: &{name}, b: &{name}) -> bool {{\nsee{i}(a) < see{i}(b)\n}}\n\n"
            );
        }
        out
    }

    /// The body of the function that makes a value out of a number.
    fn make(&self, ty: &T) -> String {
        let made = |t: &T, by: usize| format!("mk{}(n + {by})", self.number(t));
        match ty {
            T::Int => "n * 7 - 3".to_string(),
            T::Bool => "n % 2 == 0".to_string(),
            T::Float => "to_f64(n) / 4.0 - 1.0".to_string(),
            T::Str => {
                "let mut s: string = \"s\";\nfor i in 0..n % 5 {\npush(&mut s, 97 + i + n % 9);\n}\ns"
                    .to_string()
            }
            T::Vec(e) => format!(
                "let mut v: {} = [];\nfor i in 0..n % 4 {{\npush(&mut v, mk{}(i + n));\n}}\nv",
                self.name(ty),
                self.number(e)
            ),
            T::Arr(..) => String::new(),
            T::Opt(e) => format!("if n % 3 == 0 {{ none }} else {{ some({}) }}", made(e, 1)),
            T::Res(e) => format!(
                "if n % 4 == 1 {{ err(\"bad \" + to_string(n)) }} else {{ ok({}) }}",
                made(e, 2)
            ),
            T::Map(k, v) => format!(
                "let mut m: {} = new_map();\nfor i in 0..n % 5 {{\nm[mk{}(i)] = mk{}(i + n);\n}}\nm",
                self.name(ty),
                self.number(k),
                self.number(v)
            ),
            T::Set(e) => format!(
                "let mut s: {} = new_set();\nfor i in 0..n % 5 {{\ns.insert(mk{}(i));\n}}\ns",
                self.name(ty),
                self.number(e)
            ),
            T::Tuple(parts) => {
                let parts: Vec<String> =
                    parts.iter().enumerate().map(|(i, t)| made(t, i)).collect();
                format!("({})", parts.join(", "))
            }
            T::Big => "big(n * 1234567) * 987654321987654321 - n".to_string(),
            T::Char => "to_char('a' + n.rem_euclid(26))".to_string(),
            T::Struct(i) => {
                let fields: Vec<String> = self.structs[*i]
                    .iter()
                    .enumerate()
                    .map(|(at, (f, t))| format!("{f}: {}", made(t, at)))
                    .collect();
                format!("S{i} {{ {} }}", fields.join(", "))
            }
            T::Enum(_) => {
                let variants = self.variants(ty);
                let mut arms = String::new();
                for (at, (name, slots)) in variants.iter().enumerate() {
                    let holds: Vec<String> = slots
                        .iter()
                        .enumerate()
                        .map(|(by, t)| match t == ty {
                            // Smaller each time, so this comes to an end.
                            true => format!("mk{}(n / {})", self.number(t), by + 2),
                            false => made(t, by),
                        })
                        .collect();
                    let value = held(name, &holds);
                    let last = at + 1 == variants.len();
                    // Zero has to be the variant that holds nothing.
                    let pattern = if last { "_".to_string() } else { at.to_string() };
                    arms += &format!("{pattern} => {value},\n");
                }
                format!("match n % {} {{\n{arms}}}", variants.len())
            }
        }
    }

    /// Statements and an expression that work out a number from the value `x`.
    fn see(&self, ty: &T, x: &str) -> String {
        let seen = |t: &T, x: &str| format!("see{}({x})", self.number(t));
        match ty {
            T::Int => x.to_string(),
            T::Bool => format!("if {x} {{ 1 }} else {{ 0 }}"),
            T::Float => format!("if {x} > 0.5 {{ 3 }} else {{ 4 }}"),
            T::Str => format!("let mut s = len({x});\nfor c in {x} {{\ns = s * 31 + c;\n}}\ns"),
            T::Vec(e) | T::Arr(e, _) => format!(
                "let mut s = len({x});\nfor y in {x} {{\ns = s * 3 + {};\n}}\ns",
                seen(e, "y")
            ),
            T::Map(k, v) => format!(
                "let mut s = len({x});\nfor k, v in {x} {{\ns = s * 5 + {} - {};\n}}\ns",
                seen(k, "k"),
                seen(v, "v")
            ),
            T::Set(e) => format!(
                "let mut s = len({x});\nfor y in {x} {{\ns = s * 7 + {};\n}}\ns",
                seen(e, "y")
            ),
            T::Tuple(parts) => {
                let names: Vec<String> = (0..parts.len()).map(|i| format!("b{i}")).collect();
                let seen: Vec<String> = names.iter().zip(parts).map(|(b, t)| seen(t, b)).collect();
                format!(
                    "let ({}) = {x};\n{}",
                    names.join(", "),
                    seen.join(" * 3 + ")
                )
            }
            T::Big => format!("({x} % 1000).to_i64()"),
            T::Char => format!("({x} - 'a')"),
            T::Struct(i) => {
                let parts: Vec<String> = self.structs[*i]
                    .iter()
                    .map(|(f, t)| seen(t, &format!("{x}.{f}")))
                    .collect();
                parts.join(" * 3 + ")
            }
            _ => {
                let mut arms = String::new();
                for (at, (name, slots)) in self.variants(ty).iter().enumerate() {
                    let names: Vec<String> = (0..slots.len()).map(|i| format!("b{i}")).collect();
                    let mut sum = (at * 10).to_string();
                    for (b, t) in names.iter().zip(slots) {
                        sum += &format!(" + {}", seen(t, b));
                    }
                    let pattern = held(name, &names);
                    arms += &format!("{pattern} => {sum},\n");
                }
                format!("match {x} {{\n{arms}}}")
            }
        }
    }

    /// Statements that change the value `x` lends by the number `n`.
    fn change(&self, ty: &T) -> String {
        let changed = |t: &T, x: &str| format!("mod{}({x}, n + 1);", self.number(t));
        let made = |t: &T| format!("mk{}(n)", self.number(t));
        match ty {
            T::Int => "x += n;".to_string(),
            T::Bool => "x = !x;".to_string(),
            T::Float => "x = x * 0.5 + to_f64(n);".to_string(),
            T::Str => "push(x, 97 + (n & 7));".to_string(),
            T::Vec(e) => format!(
                "push(x, {});\n{}\nif n % 3 == 0 {{\nfor y in x {{\n{}\n}}\n}}",
                made(e),
                changed(e, "&mut x[0]"),
                changed(e, "y")
            ),
            T::Arr(..) => String::new(),
            T::Map(k, v) => format!(
                "let key = mk{}(n % 6);\nif contains(x, key) {{\n{}\n}} else {{\nx[key] = {};\n}}",
                self.number(k),
                changed(v, "&mut x[key]"),
                made(v)
            ),
            T::Set(e) => format!(
                "let key = mk{}(n % 6);\nif x.contains(key) {{\nx.remove(key);\n}} else {{\nx.insert(key);\n}}",
                self.number(e)
            ),
            T::Tuple(parts) => {
                let lines: Vec<String> = parts
                    .iter()
                    .enumerate()
                    .map(|(i, t)| changed(t, &format!("&mut x.{i}")))
                    .collect();
                lines.join("\n")
            }
            T::Big => "x += n;\nx *= 3;".to_string(),
            T::Char => "x = to_char('a' + (x - 'a' + n).rem_euclid(26));".to_string(),
            T::Struct(i) => {
                let lines: Vec<String> = self.structs[*i]
                    .iter()
                    .map(|(f, t)| changed(t, &format!("&mut x.{f}")))
                    .collect();
                lines.join("\n")
            }
            _ => {
                let mut arms = String::new();
                for (name, slots) in self.variants(ty) {
                    if slots.is_empty() {
                        arms += &format!("{name} => {{\nx = mk{}(n + 1);\n}}\n", self.number(ty));
                        continue;
                    }
                    let names: Vec<String> = (0..slots.len()).map(|i| format!("b{i}")).collect();
                    let lines: Vec<String> = names
                        .iter()
                        .zip(&slots)
                        .map(|(b, t)| changed(t, b))
                        .collect();
                    let pattern = held(&name, &names);
                    arms += &format!("{pattern} => {{\n{}\n}}\n", lines.join("\n"));
                }
                format!("match x {{\n{arms}}}")
            }
        }
    }
}
