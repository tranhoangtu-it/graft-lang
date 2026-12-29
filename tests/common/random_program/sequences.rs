//! What random programs do with lambdas, tuples, ranges, sets and numbers of any size.

use super::{Gen, Hold, Var, T};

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

    /// `|a, b| value`, which can look at everything around it.
    pub(super) fn lambda(&mut self, params: &[(T, Hold)], ret: &T, d: u32) -> String {
        let around: Vec<usize> = self.scopes.iter().flatten().map(|v| v.id).collect();
        let frozen = self.frozen.len();
        self.frozen.extend(around);
        let outer_ret = std::mem::replace(&mut self.ret, ret.clone());
        let loops = std::mem::take(&mut self.loops);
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
        let made = match self.rng.below(100) {
            0..=29 => self.let_parts(),
            30..=44 => self.swap(),
            45..=64 => self.grow_entry(),
            65..=79 => self.change_by_lambda(),
            _ if depth > 0 => Some(self.over_a_range(depth)),
            _ => None,
        };
        made.unwrap_or_else(|| self.let_stmt())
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
