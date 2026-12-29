//! Functions that do nothing but reckon: loops inside of loops with indexes that are right for
//! some reason, divisions, numbers with a point, and more variables than there are registers.

use super::{Gen, DIVISORS, FLOATS};

/// What there is to reckon with at a place.
#[derive(Clone, Default)]
struct Scope {
    wholes: Vec<String>,
    points: Vec<String>,
    /// Variables of loops, with whether they are below the length of the lists and never
    /// negative there.
    counters: Vec<(String, bool)>,
    loops: usize,
    /// How many rounds one more loop would be inside of.
    rounds: usize,
}

const LEN: usize = 12;
const MAX_ROUNDS: usize = 3000;

impl Gen {
    /// Adds a function and gives a call of it for `main`.
    pub(super) fn reckon(&mut self, number: usize) -> String {
        let mut scope = Scope::default();
        let mut out = format!("fn reckon{number}(p: i64, q: f64) uses io {{\n");
        scope.wholes.push("p".to_string());
        scope.points.push("q".to_string());
        for i in 0..2 + self.rng.below(16) {
            let start = self.whole(&scope, 1);
            out += &format!("let mut a{i} = {start};\n");
            scope.wholes.push(format!("a{i}"));
        }
        for i in 0..1 + self.rng.below(16) {
            let start = self.point(&scope, 1);
            out += &format!("let mut f{i}: f64 = {start};\n");
            scope.points.push(format!("f{i}"));
        }
        for list in ["v", "w"] {
            let ty = if list == "v" { "i64" } else { "f64" };
            let values: Vec<String> = (0..LEN)
                .map(|_| match list {
                    "v" => self.rng.below(50).to_string(),
                    _ => self.rng.pick(&FLOATS).to_string(),
                })
                .collect();
            out += &format!("let mut {list}: vec<{ty}> = [{}];\n", values.join(", "));
        }
        out += "let mut g: vec<vec<f64>> = [];\n";
        out += &format!("for i in 0..{LEN} {{ g.push([to_f64(i) / 4.0; {LEN}]); }}\n");
        if self.rng.pct(50) {
            out += &format!(
                "let mut r: [i64; {LEN}] = [{}; {LEN}];\n",
                self.rng.below(9)
            );
        } else {
            out += "let mut r = clone(v);\n";
        }
        scope.rounds = 1;
        for _ in 0..1 + self.rng.below(3) {
            out += &self.counting(&mut scope.clone(), 3);
        }
        for name in scope.wholes.iter().chain(&scope.points).skip(1) {
            out += &format!("print({name});\n");
        }
        out += "print(v); print(w);\nfor x in r { print(x); }\nprint(g[3]);\n}\n\n";
        self.out += &out;
        let (p, q) = (self.number(), self.rng.pick(&FLOATS).to_string());
        format!("reckon{number}({p}, {q});\n")
    }

    /// One loop with something in it.
    fn counting(&mut self, scope: &mut Scope, depth: u32) -> String {
        scope.loops += 1;
        let i = format!("i{}", self.fresh("n"));
        let below = self.rng.below(100);
        let last = scope.counters.iter().rev().find(|c| c.1).cloned();
        let (head, tail, rounds, is_index) = match (below, last) {
            (0..=24, _) => (
                format!("for {i} in 0..len(v) {{\n"),
                String::new(),
                LEN,
                true,
            ),
            (25..=34, _) => (
                format!("for {i} in 1..{LEN} {{\n"),
                String::new(),
                LEN,
                true,
            ),
            (35..=44, Some((outer, _))) => (
                format!("for {i} in {outer} + 1..{LEN} {{\n"),
                String::new(),
                LEN,
                true,
            ),
            (45..=52, Some((outer, _))) => (
                format!("for {i} in {outer}..=len(w) - 1 {{\n"),
                String::new(),
                LEN,
                true,
            ),
            (53..=62, _) => (
                format!("let mut {i} = {};\nwhile {i} >= 0 {{\n", LEN - 1),
                format!("{i} -= {};\n", 1 + self.rng.below(3)),
                LEN,
                true,
            ),
            (63..=72, _) => (
                format!("let mut {i} = 0;\nwhile {i} < len(w) {{\n"),
                format!("{i} += {};\n", 1 + self.rng.below(3)),
                LEN,
                true,
            ),
            (73..=80, _) => {
                let from =
                    self.rng
                        .pick(&["(-5)", "9223372036854775800", "(-9223372036854775808)", "3"]);
                let end = if from.contains("(-9") {
                    "(-9223372036854775801)"
                } else {
                    "9223372036854775807"
                };
                let end = if from.len() < 5 { "9" } else { end };
                (
                    format!("for {i} in {from}..{end} {{\n"),
                    String::new(),
                    LEN,
                    false,
                )
            }
            (81..=86, _) => (
                format!("for {i} in 0..{} {{\n", 1 + self.rng.below(4)),
                String::new(),
                4,
                true,
            ),
            _ => (
                format!("for {i} in 0..{} {{\n", 5 + self.rng.below(40)),
                String::new(),
                45,
                false,
            ),
        };
        let has_tail = !tail.is_empty();
        scope.rounds *= rounds;
        scope.counters.push((i, is_index));
        let mut out = head;
        for _ in 0..1 + self.rng.below(5) {
            out += &self.step(scope, depth, has_tail);
        }
        out + &tail + "}\n"
    }

    fn step(&mut self, scope: &Scope, depth: u32, has_tail: bool) -> String {
        match self.rng.below(100) {
            0..=24 => {
                let to = self.mutable(&scope.wholes);
                let op = self.rng.pick(&["=", "+=", "-=", "*=", "^=", "+="]);
                format!("{to} {op} {};\n", self.whole(scope, 2))
            }
            25..=49 => {
                let to = self.mutable(&scope.points);
                let op = self.rng.pick(&["=", "+=", "-=", "*=", "+="]);
                format!("{to} {op} {};\n", self.point(scope, 2))
            }
            50..=57 => {
                let at = self.place_of(scope);
                format!("v[{at}] = {};\n", self.whole(scope, 2))
            }
            58..=65 => {
                let at = self.place_of(scope);
                format!("w[{at}] += {};\n", self.point(scope, 2))
            }
            66..=70 => {
                let (at, to) = (self.place_of(scope), self.place_of(scope));
                format!("g[{at}][{to}] = {};\n", self.point(scope, 2))
            }
            71..=74 => {
                let at = self.place_of(scope);
                format!("r[{at}] += {};\n", self.whole(scope, 1))
            }
            75..=84 => {
                let cond = self.condition(scope);
                let one = self.step(scope, 0, true);
                let other = self.step(scope, 0, true);
                format!("if {cond} {{\n{one}}} else {{\n{other}}}\n")
            }
            85..=88 => {
                let cond = self.condition(scope);
                format!("if {cond} {{\n{}}}\n", self.step(scope, 0, true))
            }
            89..=91 if !has_tail => {
                let word = self.rng.pick(&["break", "continue"]);
                format!("if {} {{ {word}; }}\n", self.condition(scope))
            }
            _ if depth > 0 && scope.rounds * LEN <= MAX_ROUNDS => {
                self.counting(&mut scope.clone(), depth - 1)
            }
            _ => String::new(),
        }
    }

    /// One of the variables that can change: all but the first, which is a parameter.
    fn mutable(&mut self, names: &[String]) -> String {
        names[1 + self.rng.below(names.len() - 1)].clone()
    }

    /// An index that is nearly always in range.
    fn place_of(&mut self, scope: &Scope) -> String {
        let fitting: Vec<&String> = scope
            .counters
            .iter()
            .filter(|c| c.1)
            .map(|c| &c.0)
            .collect();
        if fitting.is_empty() || self.rng.pct(15) {
            let any = self.whole(scope, 1);
            return format!("rem_euclid({any}, {LEN})");
        }
        let i = fitting[self.rng.below(fitting.len())].clone();
        match self.rng.below(200) {
            0 => format!("{i} + 1"),
            1 => format!("{i} - 1"),
            2..=20 => format!("({i} + {}) % {LEN}", self.rng.below(30)),
            21..=30 => format!("{} - {i}", LEN - 1),
            31..=40 => format!("{i} / {}", 1 + self.rng.below(4)),
            41..=50 => format!("{i} & {}", [1, 3, 7][self.rng.below(3)]),
            _ => i,
        }
    }

    fn condition(&mut self, scope: &Scope) -> String {
        let op = self.rng.pick(&["<", "<=", ">", ">=", "==", "!="]);
        match self.rng.below(5) {
            0..=2 => format!("{} {op} {}", self.whole(scope, 1), self.whole(scope, 1)),
            3 => format!("{} {op} {}", self.point(scope, 1), self.point(scope, 1)),
            _ => {
                let both = self.rng.pick(&["&&", "||"]);
                let (a, b) = (self.whole(scope, 1), self.point(scope, 1));
                format!("({a} {op} 3) {both} ({b} > 0.5)")
            }
        }
    }

    fn whole(&mut self, scope: &Scope, d: u32) -> String {
        if d == 0 || self.rng.pct(20) {
            return match self.rng.below(10) {
                0..=2 => self.number(),
                3..=5 if !scope.counters.is_empty() => scope.counters
                    [self.rng.below(scope.counters.len())]
                .0
                .clone(),
                _ if scope.wholes.is_empty() => "7".to_string(),
                _ => scope.wholes[self.rng.below(scope.wholes.len())].clone(),
            };
        }
        let a = self.whole(scope, d - 1);
        match self.rng.below(20) {
            0..=8 => {
                let op = self.rng.pick(&["+", "-", "*", "&", "|", "^", "+", "-"]);
                format!("({a} {op} {})", self.whole(scope, d - 1))
            }
            9..=13 => {
                let op = self.rng.pick(&["/", "%"]);
                format!("({a} {op} {})", self.rng.pick(&DIVISORS))
            }
            14 => {
                let op = self.rng.pick(&["/", "%"]);
                format!("({a} {op} ({} | 1))", self.whole(scope, d - 1))
            }
            15 => format!(
                "({a} {} {})",
                self.rng.pick(&["<<", ">>"]),
                self.rng.below(66)
            ),
            16 if scope.loops > 0 => format!("v[{}]", self.place_of(scope)),
            17 if scope.loops > 0 => format!("r[{}]", self.place_of(scope)),
            18 => format!("max({a}, {})", self.whole(scope, d - 1)),
            _ => format!("(-{a})"),
        }
    }

    fn point(&mut self, scope: &Scope, d: u32) -> String {
        if d == 0 || self.rng.pct(20) {
            return match self.rng.below(10) {
                0..=2 => self.rng.pick(&FLOATS).to_string(),
                3 if !scope.counters.is_empty() => {
                    format!(
                        "to_f64({})",
                        scope.counters[self.rng.below(scope.counters.len())].0
                    )
                }
                _ if scope.points.is_empty() => "0.5".to_string(),
                _ => scope.points[self.rng.below(scope.points.len())].clone(),
            };
        }
        let a = self.point(scope, d - 1);
        match self.rng.below(20) {
            0..=11 => {
                let op = self.rng.pick(&["+", "-", "*", "/", "+", "*"]);
                format!("({a} {op} {})", self.point(scope, d - 1))
            }
            12 => format!("sqrt(abs({a}))"),
            13 => format!("(-{a})"),
            14 => format!("to_f64({})", self.whole(scope, d - 1)),
            15..=16 if scope.loops > 0 => format!("w[{}]", self.place_of(scope)),
            17..=18 if scope.loops > 0 => {
                format!("g[{}][{}]", self.place_of(scope), self.place_of(scope))
            }
            _ => format!("min({a}, {})", self.point(scope, d - 1)),
        }
    }
}
