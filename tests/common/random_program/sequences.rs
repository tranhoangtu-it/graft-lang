//! What random programs do with lambdas, tuples, ranges, sets and numbers of any size.

use super::super::random_chain::Use;
use super::{held, Gen, Hold, Var, T};

impl Gen {
    /// Names for a value a pattern or a loop gives: one, one for each part of a tuple, or
    /// none.
    pub(super) fn bind(&mut self, ty: &T, hold: Hold) -> String {
        if self.rng.pct(12) {
            return "_".to_string();
        }
        match ty {
            T::Tuple(parts) if self.rng.pct(60) => {
                let names: Vec<String> = parts.iter().map(|t| self.bind(t, hold)).collect();
                format!("({})", names.join(", "))
            }
            _ => {
                let name = self.fresh("b");
                self.declare(&name, ty, hold, false, 0);
                name
            }
        }
    }

    /// The same for a value inside of a pattern, where a variable can be one that changes.
    pub(super) fn bind_inside(&mut self, ty: &T, hold: Hold) -> String {
        // One with an owner would take the value out of what is matched.
        let is_copy = hold != Hold::Change && !self.types.is_owned(ty);
        if !is_copy || self.rng.pct(75) {
            return self.bind(ty, hold);
        }
        let name = self.fresh("b");
        self.declare(&name, ty, Hold::Own, true, 0);
        format!("mut {name}")
    }

    /// A pattern for part of the values of a variant, or one with a condition.
    pub(super) fn narrower(
        &mut self,
        name: &str,
        slots: &[T],
        hold: Hold,
        has_condition: bool,
    ) -> Option<String> {
        // With a condition an arm only looks, and what the others take stays whole.
        let looks = has_condition && hold == Hold::Own;
        let at = self.rng.below(slots.len());
        let mut patterns = Vec::new();
        let mut is_narrow = has_condition;
        for (i, slot) in slots.iter().enumerate() {
            let narrow = match i == at && !looks {
                true => self.narrow(slot, hold, 2),
                false => None,
            };
            patterns.push(match narrow {
                Some(p) => {
                    is_narrow = true;
                    p
                }
                _ if looks && self.types.is_owned(slot) => "_".to_string(),
                _ => self.bind_inside(slot, hold),
            });
        }
        let pattern = held(name, &patterns);
        if !has_condition {
            return is_narrow.then_some(pattern);
        }
        let around: Vec<usize> = self.scopes.iter().flatten().map(|v| v.id).collect();
        let frozen = self.frozen.len();
        self.frozen.extend(around);
        let cond = self.expr(&T::Bool, 1);
        self.frozen.truncate(frozen);
        Some(format!("{pattern} if {cond}"))
    }

    /// A pattern that not every value of the type fits.
    fn narrow(&mut self, ty: &T, hold: Hold, deep: u32) -> Option<String> {
        let names = self.scopes.last().map_or(0, Vec::len);
        let made = self.narrow_inner(ty, hold, deep);
        if let (None, Some(scope)) = (&made, self.scopes.last_mut()) {
            scope.truncate(names);
        }
        made
    }

    fn narrow_inner(&mut self, ty: &T, hold: Hold, deep: u32) -> Option<String> {
        let literal = |g: &mut Gen, all: &[&str]| Some(g.rng.pick(all).to_string());
        match ty {
            T::Int => literal(self, &["0", "1 | 5", "2..=9", "-3"]),
            T::Bool => literal(self, &["true", "false"]),
            T::Char => literal(self, &["'a'", "'b'..='k' | ' '"]),
            T::Str => literal(self, &["\"hi\"", "\"-42\" | \"\""]),
            _ if deep == 0 => None,
            T::Tuple(parts) => {
                let at = self.rng.below(parts.len());
                let mut all = Vec::new();
                for (i, t) in parts.iter().enumerate() {
                    all.push(match i == at {
                        true => self.narrow(t, hold, deep - 1)?,
                        false => self.bind_inside(t, hold),
                    });
                }
                Some(format!("({})", all.join(", ")))
            }
            _ if ty.has_variants() => {
                let variants = self.types.variants(ty);
                let (name, slots) = &variants[self.rng.below(variants.len())];
                let mut all = Vec::new();
                let mut is_narrow = variants.len() > 1;
                for t in slots {
                    let inner = match self.rng.pct(40) {
                        true => self.narrow(t, hold, deep - 1),
                        false => None,
                    };
                    is_narrow |= inner.is_some();
                    all.push(inner.unwrap_or_else(|| self.bind_inside(t, hold)));
                }
                is_narrow.then(|| held(name, &all))
            }
            _ => None,
        }
    }

    /// `|a, b| value`, which can look at everything around it.
    pub(super) fn lambda(&mut self, params: &[(T, Hold)], ret: &T, d: u32) -> String {
        let around: Vec<usize> = self.scopes.iter().flatten().map(|v| v.id).collect();
        let frozen = self.frozen.len();
        self.frozen.extend(around);
        let outer_ret = std::mem::replace(&mut self.ret, ret.clone());
        let loops = std::mem::take(&mut self.loops);
        let labels = std::mem::take(&mut self.labels);
        // It may run many times, so what it gives stays small.
        let small = std::mem::replace(&mut self.small, true);
        let moved = self.moved.clone();
        self.scopes.push(Vec::new());
        let names: Vec<String> = params.iter().map(|(t, hold)| self.bind(t, *hold)).collect();
        let body = self.expr(ret, d);
        self.scopes.pop();
        self.moved = moved;
        self.small = small;
        self.loops = loops;
        self.labels = labels;
        self.ret = outer_ret;
        self.frozen.truncate(frozen);
        let names = names.join(", ");
        match self.rng.pct(20) {
            true => format!("|{names}| {{\nlet made = {body};\nmade\n}}").replace(
                "let made =",
                &format!("let made: {} =", self.types.name(ret)),
            ),
            false => format!("|{names}| {body}"),
        }
    }

    /// A list there is, and the type of its elements.
    fn some_list(&mut self) -> Option<(Var, T)> {
        let v = self.choose(|v| v.ty.element().is_some())?;
        self.read.insert(v.id);
        let e = v.ty.element().cloned()?;
        Some((v, e))
    }

    fn range(&mut self) -> String {
        let (from, to) = (self.rng.below(5), self.rng.below(9));
        let dots = self.rng.pick(&["..", "..", "..="]);
        let more = self
            .rng
            .pick(&["", "", "", ".rev()", ".step_by(2)", ".rev().step_by(3)"]);
        format!("({from}{dots}{to}){more}")
    }

    /// A list of `e` that comes from another list or a range.
    pub(super) fn list_through(&mut self, ty: &T, e: &T, d: u32) -> String {
        if self.small {
            return self.leaf(ty);
        }
        match self.rng.below(100) {
            0..=34 => {
                if let Some((v, from)) = self.some_list() {
                    let f = self.lambda(&[(from, Hold::Look)], e, d - 1);
                    return format!("{}.map({f})", v.name);
                }
            }
            35..=49 => {
                let range = self.range();
                let f = self.lambda(&[(T::Int, Hold::Own)], e, d - 1);
                return format!("{range}.map({f})");
            }
            50..=69 => {
                if let Some(p) = self.place(ty) {
                    let f = self.lambda(&[(e.clone(), Hold::Look)], &T::Bool, d - 1);
                    return format!("{p}.filter({f})");
                }
            }
            70..=79 => {
                if let Some(p) = self.place(ty) {
                    let part = self.rng.pick(&["[..0]", "[0..]", ".rev()"]);
                    return format!("{p}{part}");
                }
            }
            80..=84 if self.types.has_order(e) => {
                if let Some(p) = self.place(ty) {
                    return format!("{p}.sorted()");
                }
            }
            _ => {
                let set = T::Set(Box::new(e.clone()));
                if let Some(p) = self.place(&set) {
                    return format!("{p}.to_vec()");
                }
            }
        }
        self.leaf(ty)
    }

    pub(super) fn int_through(&mut self, d: u32) -> String {
        let Some((v, e)) = self.some_list() else {
            let range = self.range();
            return format!("{range}.{}()", self.rng.pick(&["sum", "product", "len"]));
        };
        let look = (e, Hold::Look);
        match self.rng.below(3) {
            0 => format!(
                "{}.count({})",
                v.name,
                self.lambda(&[look], &T::Bool, d - 1)
            ),
            1 => {
                let start = self.number();
                let f = self.lambda(&[(T::Int, Hold::Own), look], &T::Int, d - 1);
                format!("{}.fold({start}, {f})", v.name)
            }
            _ => format!(
                "{}.map({}).sum()",
                v.name,
                self.lambda(&[look], &T::Int, d - 1)
            ),
        }
    }

    pub(super) fn boolean_through(&mut self, d: u32) -> String {
        let f = self.rng.pick(&["any", "all"]);
        match self.some_list() {
            Some((v, e)) => {
                let wanted = self.lambda(&[(e, Hold::Look)], &T::Bool, d - 1);
                format!("{}.{f}({wanted})", v.name)
            }
            None => {
                let range = self.range();
                let wanted = self.lambda(&[(T::Int, Hold::Own)], &T::Bool, d - 1);
                format!("{range}.{f}({wanted})")
            }
        }
    }

    pub(super) fn big(&mut self, d: u32) -> String {
        match self.rng.below(100) {
            0..=19 => format!("big({})", self.expr(&T::Int, d - 1)),
            20..=69 => {
                let op = self.rng.pick(&["+", "-", "*", "/", "%"]);
                let left = self.look(&T::Big, d - 1);
                let right = match (op, self.rng.pct(50)) {
                    ("/" | "%", _) => self
                        .rng
                        .pick(&["7", "1000000007", "big(3).pow(40)"])
                        .to_string(),
                    (_, true) => self.look(&T::Big, d - 1),
                    _ => self.expr(&T::Int, d - 1),
                };
                let plain = |s: String| s.trim_start_matches('&').to_string();
                format!("({} {op} {})", plain(left), plain(right))
            }
            70..=79 => format!("(-{})", self.expr(&T::Big, d - 1)),
            80..=89 => format!("abs({})", self.look(&T::Big, d - 1)),
            _ => self.leaf(&T::Big),
        }
    }

    /// Several variables at once, loops over ranges, and changes of maps and lists.
    pub(super) fn newer_stmt(&mut self, depth: u32) -> String {
        if Use::Direct.is_on() && self.rng.pct(20) {
            if let Some(chain) = self.chain_stmt() {
                return chain;
            }
        }
        let made = match self.rng.below(100) {
            0..=29 => self.let_parts(),
            30..=44 => self.swap(),
            45..=64 => self.grow_entry(),
            65..=79 => self.change_by_lambda(),
            80..=82 => Some(self.stored_lambda()),
            83..=85 => self.changing_lambda(),
            86..=91 => Some(self.loop_with_value()),
            _ if depth > 0 => Some(self.over_a_range(depth)),
            _ => None,
        };
        made.unwrap_or_else(|| self.let_stmt())
    }

    /// A chain of some steps over a list of any type, which is cut short or gone through.
    fn chain_stmt(&mut self) -> Option<String> {
        let (v, mut e) = self.some_list()?;
        let mut chain = v.name;
        for _ in 0..1 + self.rng.below(3) {
            let (step, to) = match self.rng.pct(60) {
                true => ("map", self.types.any(&mut self.rng)),
                false => ("filter", T::Bool),
            };
            chain += &format!(".{step}({})", self.seen_lambda(&e, &to));
            if step == "map" {
                e = to;
            }
        }
        let k = self.rng.below(4);
        Some(match self.rng.below(6) {
            0 => format!("print({chain}.first());"),
            1 => format!("print({chain}.take({k}));"),
            2 => format!("print({chain}.any({}));", self.seen_lambda(&e, &T::Bool)),
            3 => format!("print({chain}.find({}));", self.seen_lambda(&e, &T::Bool)),
            4 => format!("print({chain}.nth({k}));"),
            _ => {
                let test = self.lambda(&[(e.clone(), Hold::Look)], &T::Bool, 1);
                let (name, stops) = test[1..].split_once('|').expect("a lambda");
                let stops = stops.trim();
                let shown = match name.starts_with(|c: char| c.is_ascii_lowercase()) {
                    true => format!("print({name});\n"),
                    false => String::new(),
                };
                // It would leave the function and not the lambda here.
                let stops = match stops.contains(['?', '{']) {
                    true => String::new(),
                    false => format!("if ({stops}) {{ break; }}\n"),
                };
                format!("for {name} in {chain} {{\n{shown}{stops}print(\"round\");\n}}")
            }
        })
    }

    /// A lambda for a chain, which may say that it is called or end the program.
    fn seen_lambda(&mut self, from: &T, to: &T) -> String {
        let divides = matches!(to, T::Int | T::Bool) && self.rng.pct(30);
        let made = match divides {
            true => self.lambda(&[(from.clone(), Hold::Look)], &T::Int, 2),
            false => self.lambda(&[(from.clone(), Hold::Look)], to, 2),
        };
        let k = self.rng.below(10);
        let says = match self.rng.pct(40) {
            true => format!("print(\"step {k}\");\n"),
            false => String::new(),
        };
        let gives = match (divides, to) {
            (true, T::Bool) => "60 / (made % 4) > 6",
            (true, _) => "60 / (made % 4)",
            _ => "made",
        };
        let (name, body) = made[1..].split_once('|').expect("a lambda");
        // The type is not said anywhere else, and not every value has one of its own.
        let ty = self.types.name(if divides { &T::Int } else { to });
        let block = body.strip_prefix(" {\n");
        let body = match block.and_then(|b| b.strip_suffix("\nmade\n}")) {
            Some(body) => body.to_string(),
            None => format!("let made: {ty} = {body};"),
        };
        format!("|{name}| {{\n{says}{body}\n{gives}\n}}")
    }
    /// A variable with a lambda, which is called and handed on.
    fn stored_lambda(&mut self) -> String {
        let ret = self.types.any(&mut self.rng);
        let i = self.types.number(&ret);
        let value = self.lambda(&[(T::Int, Hold::Own)], &ret, 2);
        let (name, body) = value[1..].split_once('|').expect("a lambda");
        let value = format!("|{name}: i64|{body}");
        let (f, x) = (self.fresh("f"), self.rng.below(9));
        format!("let {f} = {value};\nshow{i}({f}({x}));\nprint([1, 2].map({f}));")
    }

    /// A lambda that gives a variable around it another value each time.
    fn changing_lambda(&mut self) -> Option<String> {
        let is_open = |v: &Var| v.mutable && v.hold == Hold::Own && !matches!(v.ty, T::Arr(..));
        let v = self.choose(is_open)?;
        self.read.insert(v.id);
        let value = self.lambda(&[(T::Int, Hold::Own)], &v.ty, 2);
        let (name, body) = value[1..].split_once('|')?;
        // It would leave the lambda that has no value to give.
        if body.contains('?') {
            return None;
        }
        let (f, x) = (self.fresh("f"), self.rng.below(9));
        let i = self.types.number(&v.ty);
        let call = match self.rng.below(3) {
            0 => format!("{f}({x});\n{f}({name});", name = x + 1),
            1 => format!("for i in 0..3 {{ {f}(i); }}"),
            _ => format!("[{x}, 7].for_each({f});"),
        };
        let v = &v.name;
        Some(format!(
            "let {f} = |{name}: i64| {{ {v} = {body}; }};\n{call}\nshow{i}(clone(&{v}));"
        ))
    }

    /// `let x = loop { .. break value; .. };`
    fn loop_with_value(&mut self) -> String {
        let ty = self.types.any(&mut self.rng);
        let (first, second) = (self.expr(&ty, 1), self.expr(&ty, 1));
        let (name, count) = (self.fresh("v"), self.fresh("n"));
        // The condition is asked in every round, so it takes nothing away.
        self.loops.push(None);
        let cond = self.expr(&T::Bool, 1);
        self.loops.pop();
        self.declare(&name, &ty, Hold::Own, false, 0);
        let (label, how) = match self.rng.pct(50) {
            true => (format!("'{name}: "), format!(" '{name}")),
            false => (String::new(), String::new()),
        };
        format!(
            "let mut {count} = 0;\nlet {name}: {} = {label}loop {{\nif {count} > 2 {{ break{how} {first}; }}\nif ({cond}) {{ break {second}; }}\n{count} += 1;\n}};",
            self.types.name(&ty)
        )
    }

    /// `let (a, mut b) = value;`
    fn let_parts(&mut self) -> Option<String> {
        let count = 2 + self.rng.below(2);
        let types: Vec<T> = (0..count).map(|_| self.types.any(&mut self.rng)).collect();
        let values: Vec<String> = types.iter().map(|t| self.expr(t, 2)).collect();
        let mut names = Vec::new();
        for t in &types {
            let mutable = self.rng.pct(50);
            let name = self.fresh("v");
            self.declare(&name, t, Hold::Own, mutable, 0);
            names.push(format!("{}{name}", if mutable { "mut " } else { "" }));
        }
        let types: Vec<String> = types.iter().map(|t| self.types.name(t)).collect();
        Some(format!(
            "let ({}): ({}) = ({});",
            names.join(", "),
            types.join(", "),
            values.join(", ")
        ))
    }

    /// New values for two variables at once.
    fn swap(&mut self) -> Option<String> {
        let is_open = |v: &Var| v.mutable && v.hold == Hold::Own && !matches!(v.ty, T::Arr(..));
        let a = self.choose(is_open)?;
        let b = self.choose(|v| is_open(v) && v.id != a.id)?;
        let grows = self.grows_here(&a) || self.grows_here(&b);
        let outer = std::mem::replace(&mut self.small, grows);
        self.read.extend([a.id, b.id]);
        let line = match a.ty == b.ty && self.rng.pct(50) {
            true if a.loops == self.loops.len() && b.loops == self.loops.len() => {
                format!("({}, {}) = ({}, {});", a.name, b.name, b.name, a.name)
            }
            _ => {
                let (x, y) = (self.expr(&a.ty, 2), self.expr(&b.ty, 2));
                format!("({}, {}) = ({x}, {y});", a.name, b.name)
            }
        };
        self.small = outer;
        Some(line)
    }

    /// A change of an entry of a map that need not be there.
    fn grow_entry(&mut self) -> Option<String> {
        let is_open = |v: &Var| v.mutable || v.hold == Hold::Change;
        let has_start = |v: &Var| matches!(&v.ty, T::Map(_, x) if matches!(**x, T::Int | T::Str | T::Vec(_) | T::Set(_) | T::Big));
        let v = self.choose(|v| is_open(v) && has_start(v))?;
        let T::Map(key, value) = &v.ty else {
            return None;
        };
        self.hidden.push(v.id);
        let outer = std::mem::replace(&mut self.small, true);
        let key = self.look(key, 1);
        let place = format!("{}[{}]", v.name, key.trim_start_matches('&'));
        let line = match &**value {
            T::Int => format!("{place} += {};", self.expr(&T::Int, 1)),
            T::Str => format!("{place} += {};", self.text()),
            T::Big => format!("{place} += {};", self.rng.below(100)),
            T::Vec(e) => format!("{place}.push({});", self.expr(e, 1)),
            T::Set(e) => format!("{place}.insert({});", self.expr(e, 1)),
            _ => String::new(),
        };
        self.small = outer;
        self.hidden.pop();
        Some(line)
    }

    fn change_by_lambda(&mut self) -> Option<String> {
        let is_open = |v: &Var| v.mutable || v.hold == Hold::Change;
        let v = self.choose(|v| is_open(v) && matches!(v.ty, T::Vec(_)))?;
        let e = v.ty.element().cloned()?;
        self.hidden.push(v.id);
        let look = (e, Hold::Look);
        let line = if self.rng.pct(40) && self.loops.is_empty() {
            let f = self.lambda(&[look], &T::Bool, 1);
            self.shrink(v.id);
            format!("{}.retain({f});", v.name)
        } else {
            let f = self.lambda(&[look], &T::Int, 1);
            format!("{}.sort_by_key({f});", v.name)
        };
        self.hidden.pop();
        Some(line)
    }

    fn over_a_range(&mut self, depth: u32) -> String {
        let before = self.moved.clone();
        let range = self.range();
        self.loops.push(None);
        self.scopes.push(Vec::new());
        let name = self.fresh("i");
        self.declare(&name, &T::Int, Hold::Look, false, 0);
        let body = self.branch(depth - 1);
        self.scopes.pop();
        self.loops.pop();
        self.moved.extend(before);
        format!("for {name} in {range} {{\n{body}\n}}")
    }
}
