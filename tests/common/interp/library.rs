//! The library functions, written a second time in Rust.

use std::cmp::Ordering;
use std::rc::Rc;

use graft::ast::{Kind, Node};
use graft::template::{self, Base, Piece, Side, Spec};

use super::values::{Place, Val};
use super::whole::Whole;
use super::{last_part, lists, Arg, Machine, Stop, R};

/// Whether a library function changes its first argument.
pub fn changes_first(name: &str) -> bool {
    matches!(
        last_part(name),
        "push"
            | "pop"
            | "push_char"
            | "insert"
            | "remove"
            | "swap_remove"
            | "truncate"
            | "clear"
            | "append"
            | "swap"
            | "reverse"
            | "sort"
            | "sort_by"
            | "sort_by_key"
            | "retain"
            | "dedup"
            | "push_back"
            | "push_front"
            | "pop_back"
            | "pop_front"
    )
}

/// Whether a function works on the place of its first argument though the variable need not be
/// one that changes. What a cell holds is the value of its place here.
pub fn lends_first(full: &str) -> bool {
    let cells = ["std::cell::", "std::refcell::"];
    let Some(name) = cells.iter().find_map(|cell| full.strip_prefix(cell)) else {
        return false;
    };
    matches!(name, "set" | "replace" | "take")
}

/// What the program says about a key that is not there.
pub fn missing_key(key: &str) -> String {
    format!("the map has no key {key}")
}

/// The constants of the library.
pub fn constant(full: &str) -> Option<Val> {
    let short = full.strip_prefix("std::").unwrap_or(full);
    Some(match short {
        "i64::MAX" => Val::Int(i64::MAX),
        "i64::MIN" => Val::Int(i64::MIN),
        "f64::MAX" => Val::Float(f64::MAX),
        "f64::MIN" => Val::Float(f64::MIN),
        "f64::EPSILON" => Val::Float(f64::EPSILON),
        "f64::INFINITY" => Val::Float(f64::INFINITY),
        "f64::NAN" => Val::Float(f64::NAN),
        "f64::PI" => Val::Float(std::f64::consts::PI),
        "f64::E" => Val::Float(std::f64::consts::E),
        _ => return None,
    })
}

fn find(s: &[u8], part: &[u8], from: usize) -> Option<usize> {
    if part.is_empty() {
        return (from <= s.len()).then_some(from);
    }
    (from..s.len().saturating_sub(part.len() - 1)).find(|&i| s[i..].starts_with(part))
}

fn is_space(b: &u8) -> bool {
    matches!(b, b' ' | 9..=13)
}

/// How many bytes the white space takes that `s` starts with, also what Unicode has beyond ASCII.
fn space_len(s: &[u8]) -> usize {
    match s {
        [b' ' | 9..=13, ..] => 1,
        [0xC2, 0x85 | 0xA0, ..] => 2,
        [0xE1, 0x9A, 0x80, ..]
        | [0xE2, 0x80, 0x80..=0x8A | 0xA8 | 0xA9 | 0xAF, ..]
        | [0xE2, 0x81, 0x9F, ..]
        | [0xE3, 0x80, 0x80, ..] => 3,
        _ => 0,
    }
}

fn trim_start(mut s: &[u8]) -> &[u8] {
    loop {
        match space_len(s) {
            0 => return s,
            n => s = &s[n..],
        }
    }
}

fn trim_end(mut s: &[u8]) -> &[u8] {
    loop {
        let last = (1..=3).find(|n| s.len() >= *n && space_len(&s[s.len() - n..]) == *n);
        match last {
            Some(n) => s = &s[..s.len() - n],
            None => return s,
        }
    }
}

/// The parts between white space of any kind.
fn words(s: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let (mut at, mut from) = (0, None);
    while at < s.len() {
        match space_len(&s[at..]) {
            0 => {
                from.get_or_insert(at);
                at += 1;
            }
            n => {
                out.extend(from.take().map(|f| &s[f..at]));
                at += n;
            }
        }
    }
    out.extend(from.map(|f| &s[f..]));
    out
}

fn split(s: &[u8], at: &[u8]) -> Vec<Val> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(to) = find(s, at, from) {
        out.push(Val::bytes(s[from..to].to_vec()));
        from = to + at.len();
    }
    out.push(Val::bytes(s[from..].to_vec()));
    out
}

/// The characters with their numbers and bytes. A byte that is part of none stands alone.
fn characters(s: &[u8]) -> Vec<(Option<u32>, &[u8])> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < s.len() {
        let one = |size: usize| {
            std::str::from_utf8(s.get(at..at + size)?)
                .ok()?
                .chars()
                .next()
        };
        let found = (1..=4).find_map(|size| Some((size, one(size)?)));
        let size = found.map_or(1, |(size, _)| size);
        out.push((found.map(|(_, c)| u32::from(c)), &s[at..at + size]));
        at += size;
    }
    out
}

/// Every letter in another case, where that is one letter as well.
fn in_case(s: &[u8], plain: fn(&char) -> bool, other: fn(char) -> Vec<char>) -> Val {
    let mut out = Vec::new();
    for (code, bytes) in characters(s) {
        let c = code.and_then(char::from_u32);
        match c.map(|c| (c, other(c))) {
            Some((c, new)) if new.len() == 1 && (!c.is_ascii() || plain(&c)) => match new[0] == c {
                true => out.extend(bytes),
                false => out.extend(new[0].to_string().bytes()),
            },
            _ => out.extend(bytes),
        }
    }
    Val::bytes(out)
}

fn chars(s: &[u8]) -> Vec<Val> {
    let all = characters(s).into_iter();
    all.map(|(code, _)| Val::Char(code.map_or(0xFFFD, i64::from)))
        .collect()
}

/// One value the way a template wants it.
fn show_as(v: &Val, spec: &Spec, width: Option<i64>, digits: Option<i64>) -> Vec<u8> {
    let mut text = Vec::new();
    let digits = digits.or(spec.digits.map(i64::from));
    let base = |i: &i64| match spec.base {
        Some(Base::Binary) => format!("{i:b}"),
        Some(Base::Octal) => format!("{i:o}"),
        Some(Base::HexUpper) => format!("{i:X}"),
        _ => format!("{i:x}"),
    };
    let prefix = spec.base.filter(|_| spec.prefix).map_or("", Base::prefix);
    match (v, digits, spec.base) {
        (Val::Float(f), Some(digits), _) => {
            text = format!("{f:.*}", digits as usize).into_bytes();
        }
        (Val::Int(i), _, Some(_)) => text = format!("{prefix}{}", base(i)).into_bytes(),
        _ => v.show(&mut text, spec.quoted),
    }
    if spec.plus && text.first() != Some(&b'-') && text != b"NaN" {
        text.insert(0, b'+');
    }
    let count = text.iter().filter(|b| *b & 0xC0 != 0x80).count();
    let width = width.map_or(spec.width as usize, |w| w.max(0) as usize);
    let missing = width.saturating_sub(count);
    let numeric = matches!(v, Val::Int(_) | Val::Float(_) | Val::Big(_));
    let fill = |count: usize| {
        spec.fill
            .unwrap_or(' ')
            .to_string()
            .repeat(count)
            .into_bytes()
    };
    match spec.side {
        _ if spec.zeros && numeric => {
            let sign = usize::from(matches!(text.first(), Some(b'-' | b'+'))) + prefix.len();
            text.splice(sign..sign, vec![b'0'; missing]);
        }
        Side::Left => text.extend(fill(missing)),
        Side::Natural if !numeric => text.extend(fill(missing)),
        Side::Natural | Side::Right => {
            text.splice(0..0, fill(missing));
        }
        Side::Center => {
            text.splice(0..0, fill(missing / 2));
            text.extend(fill(missing - missing / 2));
        }
    }
    text
}

impl<'a> Machine<'a> {
    /// The text a template with its values makes; `first` is where they start.
    fn message(&self, n: &Node, args: &[Arg], first: usize) -> Vec<u8> {
        let Some(head) = n.kids.get(first) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if head.kind != Kind::Str {
            self.value(&args[first]).show(&mut out, false);
            return out;
        }
        let mut values = args[first + 1..].iter();
        for piece in template::parse(&head.val).expect("a template") {
            match piece {
                Piece::Text(t) => out.extend_from_slice(t.as_bytes()),
                Piece::Value(spec) => {
                    let mut next = || self.value(values.next().expect("a value for everything"));
                    let width = spec.given_width.then(|| next().int());
                    let digits = spec.given_digits.then(|| next().int());
                    out.extend(show_as(&next(), &spec, width, digits));
                }
            }
        }
        out
    }

    fn fail(&self, message: &[u8], n: &Node) -> R<Val> {
        self.trap(&String::from_utf8_lossy(message), n)
    }

    /// Gives the value that was there before.
    pub(super) fn set_entry(&mut self, map: &Place, key: Val, value: Val) -> Option<Val> {
        let Val::Map(m) = self.at(map) else {
            panic!("interpreter: expected a map")
        };
        let m = Rc::make_mut(m);
        match m.iter().position(|(k, _)| k.same(&key)) {
            Some(i) => Some(std::mem::replace(&mut m[i].1, value)),
            None => {
                m.push((key, value));
                None
            }
        }
    }

    fn list_mut(&mut self, p: &Place) -> &mut Vec<Val> {
        match self.at(p) {
            Val::List(v) => Rc::make_mut(v),
            other => panic!("interpreter: expected a list, found {other:?}"),
        }
    }

    fn string_mut(&mut self, p: &Place) -> &mut Vec<u8> {
        match self.at(p) {
            Val::Str(v) => Rc::make_mut(v),
            other => panic!("interpreter: expected a string, found {other:?}"),
        }
    }

    pub(super) fn library(&mut self, full: &str, args: Vec<Arg>, n: &'a Node) -> R<Val> {
        let name = last_part(full);
        let module = full.strip_prefix("std::").unwrap_or("");
        let module = module.rsplit_once("::").map_or("", |(module, _)| module);
        match name {
            "print" | "eprint" => {
                let mut text = self.message(n, &args, 0);
                text.push(b'\n');
                if name == "print" {
                    self.out.extend(text);
                } else {
                    self.err += &String::from_utf8_lossy(&text);
                }
                return Ok(Val::Unit);
            }
            "print_text" => {
                let text = self.value(&args[0]);
                self.out.extend_from_slice(text.str());
                return Ok(Val::Unit);
            }
            "format" => return Ok(Val::bytes(self.message(n, &args, 0))),
            "panic" => {
                let text = self.message(n, &args, 0);
                return self.fail(&text, n);
            }
            "exit" => {
                let code = self.value(&args[0]).int();
                return Err(Stop::Exit(code as i32, String::new()));
            }
            "assert" => {
                if self.value(&args[0]).truth() {
                    return Ok(Val::Unit);
                }
                let text = match args.len() {
                    1 => b"assertion failed".to_vec(),
                    _ => self.message(n, &args, 1),
                };
                return self.fail(&text, n);
            }
            "assert_eq" => {
                let (left, right) = (self.value(&args[0]), self.value(&args[1]));
                if left.same(&right) {
                    return Ok(Val::Unit);
                }
                let mut text = b"left is ".to_vec();
                left.show(&mut text, true);
                text.extend_from_slice(b", right is ");
                right.show(&mut text, true);
                if args.len() > 2 {
                    text = [self.message(n, &args, 2), b": ".to_vec(), text].concat();
                }
                return self.fail(&text, n);
            }
            // Asked for only where everything has been dropped again.
            "heap_live" => return Ok(Val::Int(0)),
            _ => {}
        }
        if matches!(module, "cell" | "refcell") {
            return Ok(self.of_cell(name, &args));
        }
        if changes_first(name) {
            let Arg::At(place) = args[0].clone() else {
                panic!("interpreter: `{name}` needs a place")
            };
            if let Val::Chain(_) = self.read(&place) {
                let given: Vec<Val> = args.iter().map(|a| self.value(a)).collect();
                let answer = self.one_by_one(module, name, &given, n)?;
                return Ok(answer.unwrap_or_else(|| panic!("interpreter: `{name}` of a chain")));
            }
            let rest: Vec<Val> = args[1..].iter().map(|a| self.value(a)).collect();
            if matches!(module, "set" | "deque" | "heap") {
                return Ok(self.change_kept(module, name, &place, &rest));
            }
            if matches!(name, "retain" | "dedup" | "sort_by_key") {
                return self.change_with(name, &place, &rest);
            }
            return self.change(name, &place, &rest, n);
        }
        if name == "replace" && args.len() == 2 {
            let Arg::At(place) = args[0].clone() else {
                panic!("interpreter: `replace` needs a place")
            };
            let new = self.value(&args[1]);
            return Ok(std::mem::replace(self.at(&place), new));
        }
        let mut given: Vec<Val> = args.iter().map(|a| self.value(a)).collect();
        if let Some(v) = self.one_by_one(module, name, &given, n)? {
            return Ok(v);
        }
        if matches!(given.first(), Some(Val::Map(_))) && module == "vec" {
            // Any collection can stand where a list is looked at.
            given[0] = Val::list(given[0].listed());
        }
        if matches!(
            given.first(),
            Some(Val::List(_) | Val::Range(..) | Val::Set(_))
        ) && name != "clone"
            && name != "to_string"
        {
            if let Some(v) = self.through(module, name, &given, n)? {
                return Ok(v);
            }
        }
        self.compute(name, &given, n)
    }

    /// A cell is the place of what it holds.
    fn of_cell(&mut self, name: &str, args: &[Arg]) -> Val {
        let new = args.get(1).map(|a| self.value(a));
        match (name, args.first(), new) {
            ("new" | "get" | "into_inner", Some(cell), None) => self.value(cell),
            ("set", Some(Arg::At(place)), Some(new)) => {
                *self.at(place) = new;
                Val::Unit
            }
            ("replace", Some(Arg::At(place)), Some(new)) => std::mem::replace(self.at(place), new),
            _ => panic!("interpreter: no `{name}` of a cell"),
        }
    }

    /// The functions that change what their first argument lends them.
    fn change(&mut self, name: &str, p: &Place, rest: &[Val], n: &'a Node) -> R<Val> {
        let len = match self.read(p) {
            Val::List(v) => v.len(),
            Val::Str(s) => s.len(),
            Val::Map(_) => return Ok(self.change_map(name, p, rest)),
            other => panic!("interpreter: `{name}` of {other:?}"),
        };
        if let Val::Str(_) = self.read(p) {
            let number = match rest.first() {
                Some(Val::Int(v) | Val::Char(v)) => *v,
                _ => 0,
            };
            if name == "push" && !(0..256).contains(&number) {
                let why = format!(
                    "{number} is no byte, which goes from 0 to 255; `push_char` adds a character"
                );
                return self.trap(&why, n);
            }
            let character = u32::try_from(number).ok().and_then(char::from_u32);
            if name == "push_char" && character.is_none() {
                return self.trap(&format!("no character has the number {number}"), n);
            }
            let s = self.string_mut(p);
            match name {
                "push" => s.push(rest[0].int() as u8),
                "pop" => {
                    let Some((code, bytes)) = characters(s).pop() else {
                        return Ok(Val::option(None));
                    };
                    // A byte that is part of no character is given as its number.
                    let c = code.map_or(i64::from(bytes[0]), i64::from);
                    let left = s.len() - bytes.len();
                    s.truncate(left);
                    return Ok(Val::option(Some(Val::Char(c))));
                }
                "push_char" => {
                    let c = character.map(String::from).unwrap_or_default();
                    s.extend_from_slice(c.as_bytes());
                }
                "append" => s.extend_from_slice(rest[0].str()),
                "clear" => s.clear(),
                _ => panic!("interpreter: no `{name}` of a string"),
            }
            return Ok(Val::Unit);
        }
        match name {
            "push" => self.list_mut(p).push(rest[0].clone()),
            "pop" => return Ok(Val::option(self.list_mut(p).pop())),
            "insert" => {
                let i = rest[0].int();
                if i < 0 || i > len as i64 {
                    let why = format!("index {i} is out of range for length {len}");
                    return self.trap(&why, n);
                }
                self.list_mut(p).insert(i as usize, rest[1].clone());
            }
            "remove" => {
                let i = self.in_range(rest[0].int(), len, n)?;
                return Ok(self.list_mut(p).remove(i));
            }
            "swap_remove" => {
                let i = self.in_range(rest[0].int(), len, n)?;
                return Ok(self.list_mut(p).swap_remove(i));
            }
            "truncate" => self.list_mut(p).truncate(rest[0].int().max(0) as usize),
            "clear" => self.list_mut(p).clear(),
            "append" => self.list_mut(p).extend(rest[0].listed()),
            "swap" => {
                let i = self.in_range(rest[0].int(), len, n)?;
                let j = self.in_range(rest[1].int(), len, n)?;
                self.list_mut(p).swap(i, j);
            }
            "reverse" => self.list_mut(p).reverse(),
            "sort" => self
                .list_mut(p)
                .sort_by(|a, b| a.order(b).unwrap_or(Ordering::Equal)),
            "sort_by" => {
                let Val::Fn(less) = &rest[0] else {
                    panic!("interpreter: `sort_by` without a function")
                };
                // Insertion, which is slow and hard to get wrong.
                let items = self.read(p).items().to_vec();
                let mut sorted: Vec<Val> = Vec::with_capacity(items.len());
                for x in items {
                    let mut at = sorted.len();
                    while at > 0 {
                        let pair = vec![x.clone(), sorted[at - 1].clone()];
                        if !self.call_value(less, pair)?.comes_first() {
                            break;
                        }
                        at -= 1;
                    }
                    sorted.insert(at, x);
                }
                *self.list_mut(p) = sorted;
            }
            _ => panic!("interpreter: no `{name}` of a list"),
        }
        Ok(Val::Unit)
    }

    fn change_map(&mut self, name: &str, p: &Place, rest: &[Val]) -> Val {
        if name == "insert" {
            return Val::option(self.set_entry(p, rest[0].clone(), rest[1].clone()));
        }
        let Val::Map(m) = self.at(p) else {
            panic!("interpreter: expected a map")
        };
        let m = Rc::make_mut(m);
        match name {
            "clear" => m.clear(),
            "remove" => {
                let at = m.iter().position(|(k, _)| k.same(&rest[0]));
                return Val::option(at.map(|i| m.swap_remove(i).1));
            }
            _ => panic!("interpreter: no `{name}` of a map"),
        }
        Val::Unit
    }

    /// The functions that only look at what they are given.
    fn compute(&mut self, name: &str, a: &[Val], n: &'a Node) -> R<Val> {
        let position = |v: Option<usize>| Val::option(v.map(|i| Val::Int(i as i64)));
        Ok(match (name, a) {
            ("clone", [v]) => v.clone(),
            ("to_string", [v]) => {
                let mut text = Vec::new();
                v.show(&mut text, false);
                Val::bytes(text)
            }
            ("to_f64", [Val::Int(v)]) => Val::Float(*v as f64),
            ("to_i64", [Val::Float(v)]) => {
                // What does not fit gives the nearest number, and what is no number gives 0.
                Val::Int(*v as i64)
            }
            // Every whole number is an `i64` here.
            ("to_usize" | "to_u64", [Val::Int(v)]) if *v >= 0 => a[0].clone(),
            ("to_i64", [Val::Bool(v)]) => Val::Int(i64::from(*v)),
            ("to_i64", [Val::Char(v)]) => Val::Int(*v),
            ("to_char", [v]) => {
                let code = v.int();
                match u32::try_from(code).ok().and_then(char::from_u32) {
                    Some(_) => Val::Char(code),
                    None => return self.trap(&format!("no character has the number {code}"), n),
                }
            }
            ("to_upper" | "to_lower", [Val::Char(c)]) => {
                let c = super::values::char_of(*c);
                let new: Vec<char> = match name {
                    "to_upper" => c.to_uppercase().collect(),
                    _ => c.to_lowercase().collect(),
                };
                let new = if new.len() == 1 { new[0] } else { c };
                Val::Char(i64::from(u32::from(new)))
            }
            ("is_letter", [Val::Char(c)]) => Val::Bool(super::values::char_of(*c).is_alphabetic()),
            ("is_digit" | "is_space", [Val::Char(c)]) => {
                return self.compute(name, &[Val::Int(*c)], n);
            }
            ("cmp", [x, y]) => Val::ordering(x.order(y).unwrap_or(Ordering::Equal)),
            ("then", [Val::Variant(_, at, _), other]) => match at {
                1 => other.clone(),
                _ => a[0].clone(),
            },
            ("get", [Val::List(v), Val::Int(i)]) => {
                let at = usize::try_from(*i).ok();
                Val::option(at.and_then(|i| v.get(i)).cloned())
            }
            ("to_f64" | "to_i64", [v @ (Val::Int(_) | Val::Float(_))]) => v.clone(),
            // Of two that are equal, as the two zeros are, the second: Rust leaves that open.
            ("min", [Val::Float(x), Val::Float(y)]) => {
                Val::Float(if x.is_nan() || y <= x { *y } else { *x })
            }
            ("max", [Val::Float(x), Val::Float(y)]) => {
                Val::Float(if x.is_nan() || y >= x { *y } else { *x })
            }
            ("min", [x, y]) => if y.order(x) == Some(Ordering::Less) {
                y
            } else {
                x
            }
            .clone(),
            // Of two that are equal the second, as `min` gives the first.
            ("max", [x, y]) => if x.order(y) == Some(Ordering::Greater) {
                x
            } else {
                y
            }
            .clone(),
            ("clamp", [_, low, high]) if low.order(high) == Some(Ordering::Greater) => {
                let why = "`clamp` takes the lower bound first, and here it is above the upper one";
                return self.trap(why, n);
            }
            ("clamp", [x, low, high]) => match (x.order(low), x.order(high)) {
                (Some(Ordering::Less), _) => low.clone(),
                (_, Some(Ordering::Greater)) => high.clone(),
                _ => x.clone(),
            },
            ("new_map", []) => Val::Map(Rc::new(Vec::new())),
            ("new_set", []) => Val::set(Vec::new()),
            ("new_deque" | "new_heap", []) => Val::list(Vec::new()),
            ("gcd" | "lcm", [Val::Int(x), Val::Int(y)]) => {
                let (x, y) = (x.unsigned_abs(), y.unsigned_abs());
                let divides = |d: &u64| x % d == 0 && y % d == 0;
                let gcd = match (x, y) {
                    (0, other) | (other, 0) => other,
                    _ => (1..=x.min(y)).rev().find(divides).expect("1 divides all"),
                };
                Val::Int(match (name, gcd) {
                    ("gcd", d) => d as i64,
                    (_, 0) => 0,
                    (_, d) => ((x / d) as i64).wrapping_mul(y as i64).wrapping_abs(),
                })
            }
            ("rem_euclid", [Val::Int(_), Val::Int(0)]) => {
                return self.trap("division by zero", n);
            }
            ("rem_euclid", [Val::Int(x), Val::Int(m)]) => Val::Int(x.wrapping_rem_euclid(*m)),
            ("mul_mod", [_, _, Val::Int(m)]) | ("pow_mod", [_, _, Val::Int(m)]) if *m < 1 => {
                return self.trap(&format!("a modulus is at least 1, found {m}"), n);
            }
            ("mul_mod", [Val::Int(x), Val::Int(y), Val::Int(m)]) => {
                Val::Int(lists::mul_mod(*x, *y, *m))
            }
            ("pow_mod", [_, Val::Int(e), _]) if *e < 0 => {
                let why = format!("`pow_mod` takes no negative exponent, found {e}");
                return self.trap(&why, n);
            }
            ("pow_mod", [Val::Int(b), Val::Int(e), Val::Int(m)]) => {
                Val::Int(lists::pow_mod(*b, *e, *m))
            }
            ("primes", [Val::Int(v)]) => Val::list(
                (2..=*v)
                    .filter(|p| lists::is_prime(*p))
                    .map(Val::Int)
                    .collect(),
            ),
            ("factors" | "divisors", [Val::Int(v)]) if *v < 1 => {
                let why = format!("only numbers from 1 on have prime factors, found {v}");
                return self.trap(&why, n);
            }
            ("factors", [Val::Int(v)]) => {
                let pairs = lists::factors(*v).into_iter();
                let pair = |(p, e): (i64, i64)| Val::tuple(vec![Val::Int(p), Val::Int(e)]);
                Val::list(pairs.map(pair).collect())
            }
            ("divisors", [Val::Int(v)]) => {
                Val::list((1..=*v).filter(|d| v % d == 0).map(Val::Int).collect())
            }
            ("big", [Val::Int(_)]) => Val::Big(a[0].whole()),
            ("big", [Val::Str(s)]) => {
                let text = String::from_utf8_lossy(s).into_owned();
                match Whole::parse(&text) {
                    Some(v) => Val::Big(v),
                    None => return self.trap(&format!("`{text}` is not a whole number"), n),
                }
            }
            ("to_i64", [Val::Big(v)]) => match v.text().parse() {
                Ok(v) => Val::Int(v),
                Err(_) => return self.trap(&format!("{} does not fit an `i64`", v.text()), n),
            },
            ("to_f64", [Val::Big(v)]) => Val::Float(v.text().parse().expect("a number")),
            ("abs", [Val::Big(v)]) => Val::Big(v.abs()),
            ("pow", [Val::Big(_), Val::Int(e)]) if *e < 0 => {
                let why = format!("`pow` of whole numbers takes no negative exponent, found {e}");
                return self.trap(&why, n);
            }
            ("pow", [Val::Big(v), Val::Int(e)]) => Val::Big(v.pow(*e)),
            ("gcd", [Val::Big(v), Val::Big(w)]) => Val::Big(v.gcd(w)),
            ("isqrt", [Val::Big(v)]) if v.is_negative() => {
                return self.trap(&format!("`isqrt` of a negative number: {}", v.text()), n);
            }
            ("isqrt", [Val::Big(v)]) => Val::Big(v.isqrt()),
            ("pow_mod", [Val::Big(b), Val::Big(e), Val::Big(m)]) => Val::Big(b.pow_mod(e, m)),
            ("is_prime", [Val::Int(v)]) => Val::Bool(lists::is_prime(*v)),
            ("isqrt", [Val::Int(v)]) if *v < 0 => {
                return self.trap(&format!("`isqrt` of a negative number: {v}"), n);
            }
            ("isqrt", [Val::Int(v)]) => Val::Int(v.isqrt()),
            ("count_ones", [Val::Int(v)]) => Val::Int(i64::from(v.count_ones())),
            ("trailing_zeros", [Val::Int(v)]) => Val::Int(i64::from(v.trailing_zeros())),
            ("digits", [Val::Int(v)]) => {
                let text = v.unsigned_abs().to_string();
                Val::list(
                    text.bytes()
                        .map(|b| Val::Int(i64::from(b - b'0')))
                        .collect(),
                )
            }
            ("to_i64" | "to_f64", [Val::Str(s)]) => {
                let text = trim_start(trim_end(s));
                let word = String::from_utf8_lossy(s).into_owned();
                let parse = if name == "to_i64" {
                    "parse_i64"
                } else {
                    "parse_f64"
                };
                match self.of_string(parse, text, &[], n)? {
                    Val::Variant(_, 1, holds) => holds[0].clone(),
                    _ if name == "to_i64" => {
                        return self.trap(&format!("`{word}` is not a whole number"), n);
                    }
                    _ => return self.trap(&format!("`{word}` is not a number"), n),
                }
            }
            ("map" | "map_err" | "and_then" | "unwrap_or_else", [Val::Variant(is, i, h), f]) => {
                let Val::Fn(f) = f else {
                    panic!("interpreter: `{name}` without a function")
                };
                let good = matches!(&**is, "some" | "ok");
                match (name, good) {
                    ("map", true) | ("map_err", false) => {
                        let new = self.call_value(f, h.to_vec())?;
                        Val::variant(is, *i, vec![new])
                    }
                    ("and_then", true) => self.call_value(f, h.to_vec())?,
                    ("unwrap_or_else", true) => h[0].clone(),
                    ("unwrap_or_else", false) => self.call_value(f, Vec::new())?,
                    _ => a[0].clone(),
                }
            }
            ("is_letter", [Val::Int(v)]) => {
                Val::Bool(u8::try_from(*v).is_ok_and(|b| b.is_ascii_alphabetic()))
            }
            ("is_digit", [Val::Int(v)]) => {
                Val::Bool(u8::try_from(*v).is_ok_and(|b| b.is_ascii_digit()))
            }
            ("is_space", [Val::Int(v)]) => Val::Bool(*v == 32 || (9..=13).contains(v)),
            ("abs", [Val::Int(v)]) => Val::Int(v.wrapping_abs()),
            ("pow", [Val::Int(_), Val::Int(exponent)]) if *exponent < 0 => {
                let why = format!("`pow` of whole numbers takes no negative exponent, found {exponent}; `pow(to_f64(x), ..)` does");
                return self.trap(&why, n);
            }
            ("pow", [Val::Int(base), Val::Int(exponent)]) => {
                let mut out = 1i64;
                let (mut square, mut left) = (*base, *exponent);
                while left > 0 {
                    if left & 1 != 0 {
                        out = out.wrapping_mul(square);
                    }
                    square = square.wrapping_mul(square);
                    left >>= 1;
                }
                Val::Int(out)
            }
            ("abs", [Val::Float(v)]) => Val::Float(v.abs()),
            ("sqrt", [Val::Float(v)]) => Val::Float(v.sqrt()),
            ("trunc", [Val::Float(v)]) => Val::Float(v.trunc()),
            ("floor", [Val::Float(v)]) => Val::Float(v.floor()),
            ("ceil", [Val::Float(v)]) => Val::Float(v.ceil()),
            ("round", [Val::Float(v)]) => Val::Float(v.round()),
            ("is_nan", [Val::Float(v)]) => Val::Bool(v.is_nan()),
            ("is_finite", [Val::Float(v)]) => Val::Bool(v.is_finite()),
            (_, [Val::Variant(variant, _, holds), rest @ ..]) => {
                self.of_variant(name, variant, holds, rest, n)?
            }
            (_, [Val::Map(m), rest @ ..]) => {
                let found = || m.iter().find(|(k, _)| k.same(&rest[0]));
                match name {
                    "len" => Val::Int(m.len() as i64),
                    "is_empty" => Val::Bool(m.is_empty()),
                    "contains" => Val::Bool(found().is_some()),
                    "get" => Val::option(found().map(|(_, v)| v.clone())),
                    "get_or" => found().map_or(&rest[1], |(_, v)| v).clone(),
                    "keys" => Val::list(m.iter().map(|(k, _)| k.clone()).collect()),
                    "values" => Val::list(m.iter().map(|(_, v)| v.clone()).collect()),
                    "entries" => {
                        let entry = |(k, v): &(Val, Val)| Val::tuple(vec![k.clone(), v.clone()]);
                        Val::list(m.iter().map(entry).collect())
                    }
                    _ => panic!("interpreter: no `{name}` of a map"),
                }
            }
            (_, [Val::List(v), rest @ ..]) => match name {
                "len" => Val::Int(v.len() as i64),
                "is_empty" => Val::Bool(v.is_empty()),
                "first" => Val::option(v.first().cloned()),
                "last" => Val::option(v.last().cloned()),
                "index_of" => position(v.iter().position(|x| x.same(&rest[0]))),
                "contains" => Val::Bool(v.iter().any(|x| x.same(&rest[0]))),
                "slice" => {
                    let (from, to) = self.bounds(rest, v.len(), n)?;
                    Val::list(v[from..to].to_vec())
                }
                "join" => {
                    let text = |x: &Val| {
                        let mut out = Vec::new();
                        x.show(&mut out, false);
                        out
                    };
                    let parts: Vec<Vec<u8>> = v.iter().map(text).collect();
                    Val::bytes(parts.join(rest[0].str()))
                }
                _ => panic!("interpreter: no `{name}` of a list"),
            },
            (_, [Val::Str(s), rest @ ..]) => self.of_string(name, s, rest, n)?,
            _ => panic!("interpreter: no function `{name}` for {a:?}"),
        })
    }

    pub(super) fn bounds(&self, rest: &[Val], len: usize, n: &Node) -> R<(usize, usize)> {
        let (from, to) = (rest[0].int(), rest[1].int());
        let refuse = |i: i64, len: usize| {
            self.trap(&format!("index {i} is out of range for length {len}"), n)
        };
        if to < 0 || to > len as i64 {
            return refuse(to, len);
        }
        if from < 0 {
            return refuse(from, len);
        }
        if from > to {
            let why = format!("the slice from {from} to {to} ends before it starts");
            return self.trap(&why, n);
        }
        Ok((from as usize, to as usize))
    }

    fn of_string(&self, name: &str, s: &[u8], rest: &[Val], n: &Node) -> R<Val> {
        let position = |v: Option<usize>| Val::option(v.map(|i| Val::Int(i as i64)));
        let text = || std::str::from_utf8(s).unwrap_or("?");
        Ok(match name {
            "len" => Val::Int(s.len() as i64),
            "is_empty" => Val::Bool(s.is_empty()),
            "slice" => {
                let (from, to) = self.bounds(rest, s.len(), n)?;
                for at in [from, to] {
                    if s.get(at).is_some_and(|b| b & 0xC0 == 0x80) {
                        let why = format!("byte {at} of the text is inside of a character");
                        return self.trap(&why, n);
                    }
                }
                Val::bytes(s[from..to].to_vec())
            }
            "starts_with" => Val::Bool(s.starts_with(rest[0].str())),
            "ends_with" => Val::Bool(s.ends_with(rest[0].str())),
            "contains" => Val::Bool(find(s, rest[0].str(), 0).is_some()),
            "index_of" => position(find(s, rest[0].str(), 0)),
            "index_of_from" => position(find(s, rest[0].str(), rest[1].int().max(0) as usize)),
            "trim" => Val::bytes(trim_start(trim_end(s)).to_vec()),
            "trim_start" => Val::bytes(trim_start(s).to_vec()),
            "trim_end" => Val::bytes(trim_end(s).to_vec()),
            "split" if rest[0].str().is_empty() => {
                let parts = text().split("").map(|p| Val::bytes(p.as_bytes().to_vec()));
                Val::list(parts.collect())
            }
            "split" => Val::list(split(s, rest[0].str())),
            "lines" => {
                let mut parts = split(s, b"\n");
                // What follows the last line break is a line if there is something, and it
                // has no line break that a `\r` could be part of.
                let last = parts.pop().filter(|p| !p.str().is_empty());
                let without = |p: Val| {
                    Val::bytes(
                        p.str()
                            .strip_suffix(b"\r")
                            .map_or_else(|| p.str().to_vec(), <[u8]>::to_vec),
                    )
                };
                Val::list(parts.into_iter().map(without).chain(last).collect())
            }
            "words" => {
                let parts = words(s).into_iter();
                Val::list(parts.map(|w| Val::bytes(w.to_vec())).collect())
            }
            "chars" => Val::list(chars(s)),
            "ints" | "floats" => {
                let mut out = Vec::new();
                for word in s.split(is_space).filter(|w| !w.is_empty()) {
                    let parse = if name == "ints" {
                        "parse_i64"
                    } else {
                        "parse_f64"
                    };
                    match self.of_string(parse, word, &[], n)? {
                        Val::Variant(_, 1, holds) => out.push(holds[0].clone()),
                        _ => {
                            let word = String::from_utf8_lossy(word);
                            let what = if name == "ints" {
                                "whole number"
                            } else {
                                "number"
                            };
                            return self.trap(&format!("`{word}` is not a {what}"), n);
                        }
                    }
                }
                Val::list(out)
            }
            "count" if rest[0].str().is_empty() => Val::Int(0),
            "count" => Val::Int(split(s, rest[0].str()).len() as i64 - 1),
            "rev" => {
                let mut all = characters(s);
                all.reverse();
                let parts: Vec<&[u8]> = all.into_iter().map(|(_, b)| b).collect();
                Val::bytes(parts.concat())
            }
            "replace" if rest[0].str().is_empty() => {
                let between = String::from_utf8_lossy(rest[1].str()).into_owned();
                Val::bytes(text().replace("", &between).into_bytes())
            }
            "replace" => {
                let parts = split(s, rest[0].str());
                let parts: Vec<&[u8]> = parts.iter().map(Val::str).collect();
                Val::bytes(parts.join(rest[1].str()))
            }
            "repeat" => Val::bytes(s.repeat(rest[0].int().max(0) as usize)),
            "to_upper" | "to_lower" if std::str::from_utf8(s).is_ok() => {
                let text = String::from_utf8_lossy(s);
                let other = match name {
                    "to_upper" => text.to_uppercase(),
                    _ => text.to_lowercase(),
                };
                Val::bytes(other.into_bytes())
            }
            "to_upper" => {
                let upper = in_case(s, char::is_ascii_lowercase, |c| c.to_uppercase().collect());
                // The one letter that becomes two.
                match &upper {
                    Val::Str(bytes) => match std::str::from_utf8(bytes) {
                        Ok(text) => Val::bytes(text.replace('ß', "SS").into_bytes()),
                        Err(_) => upper,
                    },
                    _ => upper,
                }
            }
            "to_lower" => in_case(s, char::is_ascii_uppercase, |c| c.to_lowercase().collect()),
            "codes" => {
                let code = |(c, _): &(Option<u32>, &[u8])| c.unwrap_or(0xFFFD);
                let codes = characters(s);
                Val::list(codes.iter().map(|c| Val::Int(i64::from(code(c)))).collect())
            }
            "is_letter" => {
                let letter = |(c, _): &(Option<u32>, &[u8])| {
                    c.and_then(char::from_u32).is_some_and(char::is_alphabetic)
                };
                Val::Bool(!s.is_empty() && characters(s).iter().all(letter))
            }
            "is_digit" => Val::Bool(!s.is_empty() && s.iter().all(u8::is_ascii_digit)),
            "is_space" => Val::Bool(!s.is_empty() && s.iter().all(is_space)),
            "pad_start" | "pad_end" => {
                let characters = s.iter().filter(|b| **b & 0xC0 != 0x80).count() as i64;
                let filling = vec![b' '; (rest[0].int() - characters).max(0) as usize];
                Val::bytes(match name {
                    "pad_start" => [&filling, s].concat(),
                    _ => [s, &filling].concat(),
                })
            }
            "parse_i64" => Val::option(text().parse().ok().map(Val::Int)),
            "parse_f64" => Val::option(text().parse().ok().map(Val::Float)),
            _ => panic!("interpreter: no `{name}` of a string"),
        })
    }

    fn of_variant(
        &self,
        name: &str,
        variant: &str,
        holds: &[Val],
        rest: &[Val],
        n: &Node,
    ) -> R<Val> {
        let good = matches!(variant, "some" | "ok");
        let shown = |v: &Val, inside: bool| {
            let mut text = Vec::new();
            v.show(&mut text, inside);
            String::from_utf8_lossy(&text).into_owned()
        };
        let fail = |why: String| self.trap(&why, n);
        Ok(match (name, variant) {
            ("is_some" | "is_ok", _) => Val::Bool(good),
            ("is_none" | "is_err", _) => Val::Bool(!good),
            ("unwrap" | "expect" | "unwrap_or", _) if good => holds[0].clone(),
            ("unwrap_or", _) => rest[0].clone(),
            ("unwrap", "none") => {
                return fail("called `Option::unwrap()` on a `None` value".to_string());
            }
            ("unwrap", _) => {
                let why = shown(&holds[0], true);
                return fail(format!(
                    "called `Result::unwrap()` on an `Err` value: {why}"
                ));
            }
            ("expect", "none") => return fail(shown(&rest[0], false)),
            ("expect", _) => {
                let (what, why) = (shown(&rest[0], false), shown(&holds[0], true));
                return fail(format!("{what}: {why}"));
            }
            ("unwrap_err", "err") => holds[0].clone(),
            ("unwrap_err", _) => {
                let has = shown(&holds[0], true);
                return fail(format!(
                    "called `Result::unwrap_err()` on an `Ok` value: {has}"
                ));
            }
            ("ok_or", _) if good => Val::variant("ok", 0, holds.to_vec()),
            ("ok_or", _) => Val::variant("err", 1, rest.to_vec()),
            ("ok_value", _) => Val::option(good.then(|| holds[0].clone())),
            _ => panic!("interpreter: no `{name}` of `{variant}`"),
        })
    }
}
