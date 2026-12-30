//! The values of the reference interpreter, and how they are written and compared.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

use super::chains::Chain;
use super::whole::Whole;

/// One step from a value to a part of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Field(String),
    /// An element of a list, or a value a variant holds.
    Item(usize),
    /// The key or the value of an entry of a map.
    Key(usize),
    Value(usize),
}

/// Where a value is: a slot of the interpreter and the way from there.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub slot: usize,
    pub path: Vec<Step>,
}

impl Place {
    pub fn then(&self, step: Step) -> Place {
        let mut path = self.path.clone();
        path.push(step);
        Place {
            slot: self.slot,
            path,
        }
    }
}

/// Copies share their parts until one of them is changed, so a copy of a value is as
/// good as the value itself: who owns what cannot be seen from the outside.
#[derive(Clone, Debug)]
pub enum Val {
    Unit,
    Int(i64),
    Float(f64),
    Bool(bool),
    /// A character by its number.
    Char(i64),
    Str(Rc<Vec<u8>>),
    /// An array, a `vec` or a slice.
    List(Rc<Vec<Val>>),
    Struct(Rc<str>, Rc<Vec<(String, Val)>>),
    /// The name of a variant, its position in the enum, and what it holds.
    Variant(Rc<str>, usize, Rc<Vec<Val>>),
    /// In the order the entries were added.
    Map(Rc<Vec<(Val, Val)>>),
    Fn(String),
    /// The first number, the step and how many there are.
    Range(i64, i64, i64),
    /// In the order the values were added.
    Set(Rc<Vec<Val>>),
    Big(Whole),
    /// What gives its values when it is asked for them. A copy is the same chain.
    Chain(Rc<RefCell<Chain>>),
}

impl Val {
    pub fn text(s: &str) -> Val {
        Val::bytes(s.as_bytes().to_vec())
    }

    pub fn bytes(b: Vec<u8>) -> Val {
        Val::Str(Rc::new(b))
    }

    pub fn list(items: Vec<Val>) -> Val {
        Val::List(Rc::new(items))
    }

    /// This number as one of any size.
    pub fn whole(&self) -> Whole {
        match self {
            Val::Int(n) => Whole::of(*n),
            Val::Big(n) => n.clone(),
            other => panic!("interpreter: expected a whole number, found {other:?}"),
        }
    }

    pub fn set(items: Vec<Val>) -> Val {
        Val::Set(Rc::new(items))
    }

    pub fn tuple(values: Vec<Val>) -> Val {
        let name = format!("({})", ",".repeat(values.len() - 1));
        let fields = values.into_iter().enumerate();
        let fields = fields.map(|(i, v)| (i.to_string(), v)).collect();
        Val::Struct(Rc::from(name), Rc::new(fields))
    }

    /// The two values of a pair.
    pub fn pair(&self) -> (Val, Val) {
        match self {
            Val::Struct(_, fields) if fields.len() == 2 => {
                (fields[0].1.clone(), fields[1].1.clone())
            }
            other => panic!("interpreter: expected a pair, found {other:?}"),
        }
    }

    /// The numbers of a range.
    pub fn numbers(&self) -> Vec<Val> {
        match self {
            Val::Range(from, step, count) => {
                (0..*count).map(|i| Val::Int(from + step * i)).collect()
            }
            other => panic!("interpreter: expected a range, found {other:?}"),
        }
    }

    pub fn variant(name: &str, at: usize, holds: Vec<Val>) -> Val {
        Val::Variant(Rc::from(name), at, Rc::new(holds))
    }

    pub fn option(v: Option<Val>) -> Val {
        match v {
            None => Val::variant("none", 0, Vec::new()),
            Some(v) => Val::variant("some", 1, vec![v]),
        }
    }

    /// The values of something a loop goes over, as those of a list.
    pub fn listed(&self) -> Vec<Val> {
        match self {
            Val::List(v) | Val::Set(v) => v.to_vec(),
            Val::Range(..) => self.numbers(),
            Val::Map(m) => {
                let pair = |(k, v): &(Val, Val)| Val::tuple(vec![k.clone(), v.clone()]);
                m.iter().map(pair).collect()
            }
            other => panic!("interpreter: expected a collection, found {other:?}"),
        }
    }

    /// How one value stands to another.
    pub fn ordering(o: Ordering) -> Val {
        match o {
            Ordering::Less => Val::variant("Less", 0, Vec::new()),
            Ordering::Equal => Val::variant("Equal", 1, Vec::new()),
            Ordering::Greater => Val::variant("Greater", 2, Vec::new()),
        }
    }

    /// Whether the answer of a function for `sort_by` says that the first comes first.
    pub fn comes_first(&self) -> bool {
        match self {
            Val::Variant(_, at, _) => *at == 0,
            answer => answer.truth(),
        }
    }

    pub fn int(&self) -> i64 {
        match self {
            Val::Int(v) | Val::Char(v) => *v,
            other => panic!("interpreter: expected an integer, found {other:?}"),
        }
    }

    pub fn float(&self) -> f64 {
        match self {
            Val::Float(v) => *v,
            other => panic!("interpreter: expected a float, found {other:?}"),
        }
    }

    pub fn truth(&self) -> bool {
        match self {
            Val::Bool(v) => *v,
            other => panic!("interpreter: expected a boolean, found {other:?}"),
        }
    }

    pub fn str(&self) -> &[u8] {
        match self {
            Val::Str(b) => b,
            other => panic!("interpreter: expected a string, found {other:?}"),
        }
    }

    pub fn items(&self) -> &[Val] {
        match self {
            Val::List(v) => v,
            other => panic!("interpreter: expected a list, found {other:?}"),
        }
    }

    pub fn entries(&self) -> &[(Val, Val)] {
        match self {
            Val::Map(m) => m,
            other => panic!("interpreter: expected a map, found {other:?}"),
        }
    }

    pub fn step(&self, step: &Step) -> &Val {
        match (self, step) {
            (Val::Struct(_, fields), Step::Field(f)) => {
                let found = fields.iter().find(|(n, _)| n == f);
                &found
                    .unwrap_or_else(|| panic!("interpreter: no field `{f}`"))
                    .1
            }
            (Val::List(items) | Val::Set(items) | Val::Variant(_, _, items), Step::Item(i)) => {
                &items[*i]
            }
            (Val::Map(m), Step::Key(i)) => &m[*i].0,
            (Val::Map(m), Step::Value(i)) => &m[*i].1,
            (v, s) => panic!("interpreter: no {s:?} in {v:?}"),
        }
    }

    pub fn step_mut(&mut self, step: &Step) -> &mut Val {
        match (self, step) {
            (Val::Struct(_, fields), Step::Field(f)) => {
                let found = Rc::make_mut(fields).iter_mut().find(|(n, _)| n == f);
                &mut found
                    .unwrap_or_else(|| panic!("interpreter: no field `{f}`"))
                    .1
            }
            (Val::List(items) | Val::Variant(_, _, items), Step::Item(i)) => {
                &mut Rc::make_mut(items)[*i]
            }
            (Val::Map(m), Step::Value(i)) => &mut Rc::make_mut(m)[*i].1,
            (v, s) => panic!("interpreter: no {s:?} to change in {v:?}"),
        }
    }

    /// Counts the parts of the value down from `budget`, and says whether that is enough.
    pub fn is_within(&self, budget: &mut usize) -> bool {
        let own = match self {
            Val::Str(b) => 1 + b.len() / 16,
            _ => 1,
        };
        if own > *budget {
            return false;
        }
        *budget -= own;
        match self {
            Val::List(v) | Val::Set(v) | Val::Variant(_, _, v) => {
                v.iter().all(|v| v.is_within(budget))
            }
            Val::Struct(_, v) => v.iter().all(|(_, v)| v.is_within(budget)),
            Val::Map(v) => v
                .iter()
                .all(|(k, v)| k.is_within(budget) && v.is_within(budget)),
            _ => true,
        }
    }

    pub fn same(&self, other: &Val) -> bool {
        let all =
            |a: &[Val], b: &[Val]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y));
        match (self, other) {
            (Val::Unit, Val::Unit) => true,
            (Val::Int(a) | Val::Char(a), Val::Int(b) | Val::Char(b)) => a == b,
            (Val::Float(a), Val::Float(b)) => a == b,
            (Val::Bool(a), Val::Bool(b)) => a == b,
            (Val::Str(a), Val::Str(b)) => a == b,
            (Val::List(a), Val::List(b)) => all(a, b),
            (Val::Big(a), Val::Big(b)) => a == b,
            (Val::Range(..), Val::Range(..)) => match (self, other) {
                (Val::Range(a, b, c), Val::Range(x, y, z)) => (a, b, c) == (x, y, z),
                _ => false,
            },
            (Val::Set(a), Val::Set(b)) => {
                a.len() == b.len() && a.iter().all(|x| b.iter().any(|y| x.same(y)))
            }
            (Val::Struct(_, a), Val::Struct(_, b)) => {
                a.iter().zip(b.iter()).all(|((_, x), (_, y))| x.same(y))
            }
            (Val::Variant(_, i, a), Val::Variant(_, j, b)) => i == j && all(a, b),
            (Val::Map(a), Val::Map(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .all(|(k, v)| b.iter().any(|(l, w)| k.same(l) && v.same(w)))
            }
            (a, b) => panic!("interpreter: cannot compare {a:?} with {b:?}"),
        }
    }

    /// `None` when a number that is none is part of the answer.
    pub fn order(&self, other: &Val) -> Option<Ordering> {
        fn all<'v>(
            a: impl Iterator<Item = &'v Val>,
            b: impl Iterator<Item = &'v Val>,
        ) -> Option<Ordering> {
            for (x, y) in a.zip(b) {
                match x.order(y) {
                    Some(Ordering::Equal) => {}
                    decided => return decided,
                }
            }
            Some(Ordering::Equal)
        }
        match (self, other) {
            (Val::Int(a) | Val::Char(a), Val::Int(b) | Val::Char(b)) => Some(a.cmp(b)),
            (Val::Float(a), Val::Float(b)) => a.partial_cmp(b),
            (Val::Big(a), Val::Big(b)) => Some(a.order(b)),
            (Val::Bool(a), Val::Bool(b)) => Some(a.cmp(b)),
            (Val::Str(a), Val::Str(b)) => Some(a.cmp(b)),
            (Val::Unit, Val::Unit) => Some(Ordering::Equal),
            (Val::List(a), Val::List(b)) => {
                Some(all(a.iter(), b.iter())?.then(a.len().cmp(&b.len())))
            }
            (Val::Struct(_, a), Val::Struct(_, b)) => {
                all(a.iter().map(|(_, v)| v), b.iter().map(|(_, v)| v))
            }
            (Val::Variant(_, i, a), Val::Variant(_, j, b)) => match i.cmp(j) {
                Ordering::Equal => all(a.iter(), b.iter()),
                decided => Some(decided),
            },
            (a, b) => panic!("interpreter: cannot order {a:?} and {b:?}"),
        }
    }

    /// Writes the value; strings stand in quotes `inside` of another value.
    pub fn show(&self, out: &mut Vec<u8>, inside: bool) {
        let put = |out: &mut Vec<u8>, s: &str| out.extend_from_slice(s.as_bytes());
        match self {
            Val::Unit if inside => put(out, "()"),
            Val::Unit => {}
            Val::Int(v) => put(out, &v.to_string()),
            Val::Float(v) if inside => put(out, &float_text(*v)),
            Val::Float(v) => put(out, &v.to_string()),
            Val::Char(c) => {
                let c = char_of(*c);
                match c {
                    '\'' if inside => put(out, "'\\''"),
                    '"' if inside => put(out, "'\"'"),
                    c if inside => {
                        let mut quoted = Vec::new();
                        quote(&mut quoted, c.to_string().as_bytes());
                        out.push(b'\'');
                        out.extend_from_slice(&quoted[1..quoted.len() - 1]);
                        out.push(b'\'');
                    }
                    c => put(out, &c.to_string()),
                }
            }
            Val::Bool(v) => put(out, &v.to_string()),
            Val::Str(b) if inside => quote(out, b),
            Val::Str(b) => out.extend_from_slice(b),
            Val::Fn(_) => put(out, "<fn>"),
            Val::List(items) => {
                put(out, "[");
                show_all(out, items);
                put(out, "]");
            }
            Val::Range(..) => Val::list(self.numbers()).show(out, inside),
            Val::Big(n) => put(out, &n.text()),
            Val::Set(items) => {
                put(out, "{");
                show_all(out, items);
                put(out, "}");
            }
            Val::Struct(name, fields) if name.starts_with('(') => {
                put(out, "(");
                let values: Vec<Val> = fields.iter().map(|(_, v)| v.clone()).collect();
                show_all(out, &values);
                put(out, ")");
            }
            Val::Struct(name, fields) if fields.is_empty() => put(out, name),
            Val::Struct(name, fields) => {
                put(out, &format!("{name} {{ "));
                for (i, (field, v)) in fields.iter().enumerate() {
                    put(out, if i > 0 { ", " } else { "" });
                    put(out, &format!("{field}: "));
                    v.show(out, true);
                }
                put(out, " }");
            }
            Val::Variant(name, _, holds) if name.contains('{') => {
                let (name, fields) = name.split_once('{').expect("the names");
                put(out, name);
                let fields = fields.trim_end_matches('}').split(',');
                for (i, (field, v)) in fields.zip(holds.iter()).enumerate() {
                    put(out, if i > 0 { ", " } else { " { " });
                    put(out, &format!("{field}: "));
                    v.show(out, true);
                }
                put(out, " }");
            }
            Val::Variant(name, _, holds) => {
                put(
                    out,
                    match &**name {
                        "some" => "Some",
                        "none" => "None",
                        "ok" => "Ok",
                        "err" => "Err",
                        name => name,
                    },
                );
                if !holds.is_empty() {
                    put(out, "(");
                    show_all(out, holds);
                    put(out, ")");
                }
            }
            Val::Map(entries) => {
                put(out, "{");
                for (i, (k, v)) in entries.iter().enumerate() {
                    put(out, if i > 0 { ", " } else { "" });
                    k.show(out, true);
                    put(out, ": ");
                    v.show(out, true);
                }
                put(out, "}");
            }
            Val::Chain(_) => panic!("interpreter: a chain is no text"),
        }
    }
}

pub fn char_of(number: i64) -> char {
    let c = u32::try_from(number).ok().and_then(char::from_u32);
    c.expect("interpreter: a character")
}

fn show_all(out: &mut Vec<u8>, items: &[Val]) {
    for (i, v) in items.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        v.show(out, true);
    }
}

fn quote(out: &mut Vec<u8>, bytes: &[u8]) {
    out.push(b'"');
    for &b in bytes {
        match b {
            b'"' | b'\\' => out.extend_from_slice(&[b'\\', b]),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            0 => out.extend_from_slice(b"\\0"),
            b => out.push(b),
        }
    }
    out.push(b'"');
}

/// The fewest digits that read back as the same number, with an exponent for very
/// large and very small ones.
pub fn float_text(v: f64) -> String {
    let size = v.abs();
    if v.is_nan() || v.is_infinite() {
        return v.to_string();
    }
    if size >= 1e16 || size > 0.0 && size < 1e-4 {
        return format!("{v:e}");
    }
    let text = v.to_string();
    if text.contains('.') {
        text
    } else {
        text + ".0"
    }
}
