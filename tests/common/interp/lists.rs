//! The functions of the library that go through lists, ranges, sets, deques and heaps, many
//! of them with a function they are given. Written a second time, and as plainly as possible.
//!
//! A deque and a heap are lists here, the heap a sorted one.

use std::cmp::Ordering;

use graft::ast::Node;

use super::values::{Place, Val};
use super::{Machine, R};

fn less(a: &Val, b: &Val) -> bool {
    a.order(b) == Some(Ordering::Less)
}

fn sorted(v: &[Val]) -> Vec<Val> {
    let mut out = v.to_vec();
    out.sort_by(|a, b| a.order(b).unwrap_or(Ordering::Equal));
    out
}

fn pair(a: Val, b: Val) -> Val {
    Val::tuple(vec![a, b])
}

fn without_twins(v: &[Val]) -> Vec<Val> {
    let mut out: Vec<Val> = Vec::new();
    for x in v {
        if !out.iter().any(|y| y.same(x)) {
            out.push(x.clone());
        }
    }
    out
}

/// All orders of the values: each of them first, before all orders of the others.
fn orders(v: &[Val]) -> Vec<Vec<Val>> {
    if v.is_empty() {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for (i, first) in v.iter().enumerate() {
        let others = [&v[..i], &v[i + 1..]].concat();
        for rest in orders(&others) {
            out.push([vec![first.clone()], rest].concat());
        }
    }
    out
}

/// All choices of `size` values: those with the first one, then those without.
fn choices(v: &[Val], size: usize) -> Vec<Vec<Val>> {
    if size == 0 {
        return vec![Vec::new()];
    }
    let Some((first, others)) = v.split_first() else {
        return Vec::new();
    };
    let with = choices(others, size - 1).into_iter();
    let mut out: Vec<Vec<Val>> = with
        .map(|rest| [vec![first.clone()], rest].concat())
        .collect();
    out.extend(choices(others, size));
    out
}

/// The prime factors of `n`, found by trying, with their exponents.
pub(super) fn factors(n: i64) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    let mut left = n;
    let mut p = 2;
    while left > 1 {
        if p > 1 << 20 || p * p > left {
            // What is left is a prime, or the product of two large ones.
            let root = (p..).take_while(|d| d * d <= left).find(|d| left % d == 0);
            let more = root.map_or(vec![left], |d| vec![d, left / d]);
            for q in more {
                match out.last_mut() {
                    Some(last) if last.0 == q => last.1 += 1,
                    _ => out.push((q, 1)),
                }
            }
            break;
        }
        let mut times = 0;
        while left % p == 0 {
            left /= p;
            times += 1;
        }
        if times > 0 {
            out.push((p, times));
        }
        p += 1;
    }
    out
}

/// What a value that is none of these gives back.
fn held(v: &Val) -> Option<&Val> {
    match v {
        Val::Variant(name, _, holds) if &**name == "some" => holds.first(),
        _ => None,
    }
}

impl<'a> Machine<'a> {
    /// The answer of the function `f`, which is given `args`.
    fn ask(&mut self, f: &Val, args: Vec<Val>) -> R<Val> {
        match f {
            Val::Fn(name) => self.call_value(&name.clone(), args),
            other => panic!("interpreter: {other:?} is no function"),
        }
    }

    /// The functions that change a deque, a heap or a set, by the module they are in.
    pub(super) fn change_kept(&mut self, module: &str, name: &str, p: &Place, x: &[Val]) -> Val {
        let mut items = match self.read(p) {
            Val::Set(v) | Val::List(v) => v.to_vec(),
            other => panic!("interpreter: `{name}` of {other:?}"),
        };
        let at = |items: &[Val]| items.iter().position(|y| y.same(&x[0]));
        let result = match (module, name) {
            (_, "clear") => {
                items.clear();
                Val::Unit
            }
            ("set", "insert") => {
                let is_new = at(&items).is_none();
                if is_new {
                    items.push(x[0].clone());
                }
                Val::Bool(is_new)
            }
            ("set", "remove") => Val::Bool(at(&items).map(|i| items.swap_remove(i)).is_some()),
            ("heap", "push") => {
                items.push(x[0].clone());
                items = sorted(&items);
                Val::Unit
            }
            ("heap", "pop") | (_, "pop_front") => {
                let first = (!items.is_empty()).then(|| items.remove(0));
                Val::option(first)
            }
            (_, "push_back") => {
                items.push(x[0].clone());
                Val::Unit
            }
            (_, "push_front") => {
                items.insert(0, x[0].clone());
                Val::Unit
            }
            (_, "pop_back") => Val::option(items.pop()),
            _ => panic!("interpreter: no `{name}` of a {module}"),
        };
        *self.at(p) = match module {
            "set" => Val::set(items),
            _ => Val::list(items),
        };
        result
    }

    /// The functions that change a list with the help of another one.
    pub(super) fn change_with(&mut self, name: &str, p: &Place, rest: &[Val]) -> R<Val> {
        let items = self.read(p).items().to_vec();
        let mut out = Vec::new();
        match name {
            "retain" => {
                for x in items {
                    if self.ask(&rest[0], vec![x.clone()])?.truth() {
                        out.push(x);
                    }
                }
            }
            "dedup" => {
                for x in items {
                    if out.last().is_none_or(|y: &Val| !y.same(&x)) {
                        out.push(x);
                    }
                }
            }
            "sort_by_key" => {
                let mut keyed = Vec::new();
                for x in items {
                    keyed.push((self.ask(&rest[0], vec![x.clone()])?, x));
                }
                keyed.sort_by(|a, b| a.0.order(&b.0).unwrap_or(Ordering::Equal));
                out = keyed.into_iter().map(|(_, x)| x).collect();
            }
            _ => panic!("interpreter: no `{name}` of a list"),
        }
        *self.at(p) = Val::list(out);
        Ok(Val::Unit)
    }

    /// The functions that only look at a list, a range, a set, a deque or a heap. `None` when
    /// there is none of this name.
    pub(super) fn through(
        &mut self,
        module: &str,
        name: &str,
        a: &[Val],
        n: &'a Node,
    ) -> R<Option<Val>> {
        let range = match &a[0] {
            Val::Range(from, step, count) => Some((*from, *step, *count)),
            _ => None,
        };
        let v: Vec<Val> = match &a[0] {
            Val::List(v) | Val::Set(v) => v.to_vec(),
            Val::Range(..) => a[0].numbers(),
            _ => return Ok(None),
        };
        let rest = &a[1..];
        let number = |i: usize| Val::Int(i as i64);
        if let Some((from, step, count)) = range {
            match name {
                "rev" => return Ok(Some(Val::Range(from + (count - 1) * step, -step, count))),
                "step_by" => {
                    let by = rest[0].int();
                    if by < 1 {
                        return self.trap(&format!("a step is at least 1, found {by}"), n);
                    }
                    let count = (count + by - 1) / by;
                    return Ok(Some(Val::Range(from, step * by, count)));
                }
                _ => {}
            }
        }
        Ok(Some(match (name, rest) {
            ("len", []) => number(v.len()),
            ("is_empty", []) => Val::Bool(v.is_empty()),
            ("contains", [x]) => Val::Bool(v.iter().any(|y| y.same(x))),
            ("to_vec", []) => Val::list(v),
            ("front" | "peek", []) => Val::option(v.first().cloned()),
            ("back", []) => Val::option(v.last().cloned()),
            ("union", [Val::Set(w)]) => Val::set(without_twins(&[v, w.to_vec()].concat())),
            ("intersection", [Val::Set(w)]) => {
                let both = |x: &Val| w.iter().any(|y| y.same(x));
                Val::set(v.into_iter().filter(both).collect())
            }
            ("difference", [Val::Set(w)]) => {
                let alone = |x: &Val| !w.iter().any(|y| y.same(x));
                Val::set(v.into_iter().filter(alone).collect())
            }
            _ if module == "set" || module == "deque" || module == "heap" => return Ok(None),
            ("rev", []) => Val::list(v.into_iter().rev().collect()),
            ("sorted" | "to_heap", []) => Val::list(sorted(&v)),
            ("to_set", []) => Val::set(without_twins(&v)),
            ("to_map", []) => {
                let mut out: Vec<(Val, Val)> = Vec::new();
                for x in &v {
                    let (key, value) = x.pair();
                    match out.iter_mut().find(|(k, _)| k.same(&key)) {
                        Some(entry) => entry.1 = value,
                        None => out.push((key, value)),
                    }
                }
                Val::Map(out.into())
            }
            ("counts", []) => {
                let count = |x: &Val| v.iter().filter(|y| y.same(x)).count();
                let all = without_twins(&v).into_iter();
                Val::Map(
                    all.map(|x| (x.clone(), number(count(&x))))
                        .collect::<Vec<_>>()
                        .into(),
                )
            }
            ("permutations", []) => Val::list(orders(&v).into_iter().map(Val::list).collect()),
            ("combinations", [size]) => {
                let all = match usize::try_from(size.int()) {
                    Ok(size) => choices(&v, size),
                    Err(_) => Vec::new(),
                };
                Val::list(all.into_iter().map(Val::list).collect())
            }
            ("lower_bound", [x]) => number(v.iter().filter(|y| less(y, x)).count()),
            ("upper_bound", [x]) => number(v.iter().filter(|y| !less(x, y)).count()),
            ("flatten", []) => Val::list(v.iter().flat_map(|x| x.items().to_vec()).collect()),
            ("enumerate", []) => {
                let pairs = v.into_iter().enumerate();
                Val::list(pairs.map(|(i, x)| pair(number(i), x)).collect())
            }
            ("zip", [w]) => {
                let pairs = v.into_iter().zip(w.items().to_vec());
                Val::list(pairs.map(|(x, y)| pair(x, y)).collect())
            }
            ("chunks" | "windows", [size]) => {
                let size = size.int();
                if size < 1 {
                    return self.trap(&format!("`{name}` takes at least 1, found {size}"), n);
                }
                let part = |p: &[Val]| Val::list(p.to_vec());
                Val::list(match name {
                    "chunks" => v.chunks(size as usize).map(part).collect(),
                    _ => v.windows(size as usize).map(part).collect(),
                })
            }
            ("sum" | "product", []) if matches!(v.first(), Some(Val::Big(_))) => {
                let mut out = v[0].whole();
                for x in &v[1..] {
                    out = match name {
                        "sum" => out.add(&x.whole()),
                        _ => out.mul(&x.whole()),
                    };
                }
                Val::Big(out)
            }
            ("sum" | "product", []) => {
                let is_float = matches!(n.ty.get(), Some(graft::types::Ty::F64));
                let ints = || v.iter().map(Val::int);
                let floats = || v.iter().map(Val::float);
                match (name, is_float) {
                    ("sum", false) => Val::Int(ints().fold(0, i64::wrapping_add)),
                    ("sum", true) => Val::Float(floats().fold(-0.0, |a, b| a + b)),
                    (_, false) => Val::Int(ints().fold(1, i64::wrapping_mul)),
                    (_, true) => Val::Float(floats().fold(1.0, |a, b| a * b)),
                }
            }
            ("min" | "max" | "min_by_key" | "max_by_key", _) => {
                let mut best: Option<(Val, Val)> = None;
                for x in v {
                    let key = match rest {
                        [f] => self.ask(f, vec![x.clone()])?,
                        _ => x.clone(),
                    };
                    let better = best.as_ref().is_none_or(|(b, _)| match name {
                        "min" | "min_by_key" => less(&key, b),
                        // The last of several.
                        "max_by_key" => !less(&key, b),
                        _ => matches!(key.order(b), Some(Ordering::Greater | Ordering::Equal)),
                    });
                    if better {
                        best = Some((key, x));
                    }
                }
                match best {
                    Some((_, x)) => x,
                    None => return self.trap(&format!("an empty list has no `{name}`"), n),
                }
            }
            ("fold", [start, f]) => {
                let mut out = start.clone();
                for x in v {
                    out = self.ask(f, vec![out, x])?;
                }
                out
            }
            ("map" | "flat_map" | "filter_map", [f]) => {
                let mut out = Vec::new();
                for x in v {
                    let y = self.ask(f, vec![x])?;
                    match name {
                        "map" => out.push(y),
                        "flat_map" => out.extend_from_slice(y.items()),
                        _ => out.extend(held(&y).cloned()),
                    }
                }
                Val::list(out)
            }
            ("filter" | "partition" | "count", [f]) => {
                let (mut yes, mut no) = (Vec::new(), Vec::new());
                for x in v {
                    match self.ask(f, vec![x.clone()])?.truth() {
                        true => yes.push(x),
                        false => no.push(x),
                    }
                }
                match name {
                    "filter" => Val::list(yes),
                    "count" => number(yes.len()),
                    _ => pair(Val::list(yes), Val::list(no)),
                }
            }
            ("for_each", [f]) => {
                for x in v {
                    self.ask(f, vec![x])?;
                }
                Val::Unit
            }
            ("any" | "all" | "find" | "position", [f]) => {
                let mut found = None;
                for (i, x) in v.into_iter().enumerate() {
                    if self.ask(f, vec![x.clone()])?.truth() != (name == "all") {
                        found = Some((i, x));
                        break;
                    }
                }
                match name {
                    "any" => Val::Bool(found.is_some()),
                    "all" => Val::Bool(found.is_none()),
                    "find" => Val::option(found.map(|(_, x)| x)),
                    _ => Val::option(found.map(|(i, _)| number(i))),
                }
            }
            _ => return Ok(None),
        }))
    }
}

/// What is left of `a * b` after a division by `m`.
pub(super) fn mul_mod(a: i64, b: i64, m: i64) -> i64 {
    (i128::from(a) * i128::from(b)).rem_euclid(i128::from(m)) as i64
}

pub(super) fn pow_mod(base: i64, exponent: i64, m: i64) -> i64 {
    if exponent == 0 {
        return 1 % m;
    }
    let half = pow_mod(base, exponent / 2, m);
    let whole = mul_mod(half, half, m);
    match exponent % 2 {
        0 => whole,
        _ => mul_mod(whole, base, m),
    }
}

pub(super) fn is_prime(n: i64) -> bool {
    if n < 1 << 40 {
        return n > 1 && (2..).take_while(|d| d * d <= n).all(|d| n % d != 0);
    }
    // Every number passes this test for at most a quarter of the bases, unless it is prime.
    let twos = (n - 1).trailing_zeros();
    (2..60).filter(|a| n % a != 0 || *a == n).count() == 58
        && (2..60).all(|a| {
            let mut x = pow_mod(a, (n - 1) >> twos, n);
            let mut passes = x == 1 || x == n - 1;
            for _ in 1..twos {
                x = mul_mod(x, x, n);
                passes |= x == n - 1;
            }
            passes
        })
}
