//! The values of constants, worked out when the program is compiled.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::ast::{int_value, wide_value, Kind, Node};
use crate::defs::{last_part, module_of, Signatures};
use crate::types::{Ty, I128, U64};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Int(i64),
    /// The bits of a number of 128.
    Wide(u128),
    Float(f64),
    Bool(bool),
    Text(String),
    /// The elements of an array or the fields of a struct in the order of its
    /// declaration.
    Group(Vec<Value>),
    /// A variant by its position, and what it holds.
    Variant(usize, Vec<Value>),
}

/// How far constants may refer to other constants.
const MAX_DEPTH: usize = 256;

/// The parts all values together may have that are worked out for one constant: numbers,
/// fields, elements, and every eight bytes of a string.
const MAX_WORK: usize = 1 << 20;

type Found<'n> = Result<Value, (&'n Node, String)>;

/// The value of the expression `n` of a constant of type `want` in `module`, or
/// the node that has none and why.
pub(crate) fn evaluate<'n>(sigs: &Signatures, module: &str, n: &'n Node, want: Ty) -> Found<'n> {
    let shared = Shared::default();
    Evaluator {
        sigs,
        module,
        shared: &shared,
    }
    .value(n, Some(want))
}

#[derive(Default)]
struct Shared {
    /// The constants worked out so far, by full name.
    known: RefCell<HashMap<String, Value>>,
    /// Those being worked out, the outermost first.
    open: RefCell<Vec<String>>,
    work: Cell<usize>,
}

struct Evaluator<'s> {
    sigs: &'s Signatures,
    module: &'s str,
    shared: &'s Shared,
}

/// How many parts a value has, those of its parts not counted.
fn parts_of(v: &Value) -> usize {
    1 + match v {
        Value::Text(s) => s.len() / 8,
        Value::Group(parts) | Value::Variant(_, parts) => parts.len(),
        _ => 0,
    }
}

/// How many parts a value has in all.
fn size_of(v: &Value) -> usize {
    match v {
        Value::Group(parts) | Value::Variant(_, parts) => {
            1 + parts.iter().map(size_of).sum::<usize>()
        }
        _ => parts_of(v),
    }
}

impl Evaluator<'_> {
    fn value<'n>(&self, n: &'n Node, want: Option<Ty>) -> Found<'n> {
        let found = self.value_of(n, want)?;
        self.count(n, parts_of(&found))?;
        Ok(found)
    }

    /// Notes work, and refuses more than there may be.
    fn count<'n>(&self, n: &'n Node, parts: usize) -> Result<(), (&'n Node, String)> {
        let work = self.shared.work.get().saturating_add(parts);
        self.shared.work.set(work);
        if work > MAX_WORK {
            return Err((
                n,
                "this constant is too large; build it in a function".to_string(),
            ));
        }
        Ok(())
    }

    fn value_of<'n>(&self, n: &'n Node, want: Option<Ty>) -> Found<'n> {
        let refuse = |why: &str| Err((n, why.to_string()));
        match n.kind {
            Kind::Int if n.ty.get().or(want).is_some_and(Ty::is_wide) => {
                Ok(Value::Wide(wide_value(&n.val).unwrap_or(0)))
            }
            Kind::Int => {
                let v = int_value(&n.val).unwrap_or(0);
                Ok(match want {
                    Some(Ty::F64) => Value::Float(v as f64),
                    Some(Ty::F32) => Value::Float(f64::from(v as f32)),
                    _ => Value::Int(v),
                })
            }
            Kind::Float => Ok(Value::Float(match want {
                Some(Ty::F32) => f64::from(n.val.parse::<f32>().unwrap_or(0.0)),
                _ => n.val.parse().unwrap_or(0.0),
            })),
            Kind::Char => Ok(Value::Int(super::matches::literal(n).unwrap_or(0))),
            Kind::Bool => Ok(Value::Bool(n.val == "true")),
            Kind::Str => Ok(Value::Text(n.val.clone())),
            Kind::Unary => match (n.val.as_str(), self.value(&n.kids[0], want)?) {
                ("-", Value::Int(v)) => Ok(Value::Int(v.wrapping_neg())),
                ("-", Value::Wide(v)) => Ok(Value::Wide(v.wrapping_neg())),
                ("!", Value::Wide(v)) => Ok(Value::Wide(!v)),
                ("-", Value::Float(v)) => Ok(Value::Float(-v)),
                ("!", Value::Bool(v)) => Ok(Value::Bool(!v)),
                ("!", Value::Int(v)) => Ok(Value::Int(match n.kids[0].ty.get() {
                    Some(Ty::Int(kind)) => kind.fit(!v),
                    _ => !v,
                })),
                _ => refuse("this operator does not fit its operand"),
            },
            Kind::Binary => self.binary(n, want),
            Kind::ArrayLit => {
                let elem = want.and_then(Ty::element);
                self.all(n.kids.iter().map(|k| (k, elem)))
                    .map(Value::Group)
            }
            Kind::ArrayRepeat => {
                let elem = want.and_then(Ty::element);
                let one = self.value(&n.kids[0], elem)?;
                let count = int_value(&n.kids[1].val).unwrap_or(0).max(0) as usize;
                self.count(n, size_of(&one).saturating_mul(count))?;
                Ok(Value::Group(vec![one; count]))
            }
            Kind::Var => self.name(n),
            Kind::Call if self.sigs.variant(&self.full(&n.val)).is_some() => {
                self.variant(n, want)
            }
            Kind::Call if super::number_type(&n.val).is_some() && n.kids.len() == 1 => {
                // `let x: u128 = 0xffff_ffff_ffff_ffff;`
                let own = n.ty.get().filter(|t| t.is_wide());
                let to = own.or(super::number_type(&n.val));
                let hint = to.filter(|t| *t == Ty::F32 || own.is_some());
                let value = self.value(&n.kids[0], hint)?;
                if let Some(value) = to.and_then(|to| converted(&value, n.kids[0].ty.get(), to)) {
                    return Ok(value);
                }
                match (value, to) {
                    // A variant by its position, if it has no number of its own.
                    (Value::Variant(at, _), Some(to)) if to.is_whole() => {
                        let owner = n.kids[0].ty.get().map(|t| t.name()).unwrap_or_default();
                        let number = format!("{owner}::{}", crate::parser::NUMBER);
                        match (self.sigs.function(&number).is_some(), to) {
                            (true, _) => refuse("the number of this variant is not known here; write it down"),
                            (_, Ty::Int(kind)) => Ok(Value::Int(kind.fit(at as i64))),
                            _ => Ok(Value::Int(at as i64)),
                        }
                    }
                    (Value::Float(v), Some(Ty::F32)) => Ok(Value::Float(f64::from(v as f32))),
                    (Value::Int(v), Some(Ty::I64)) => Ok(Value::Int(v)),
                    (Value::Int(v), Some(Ty::Int(kind))) => Ok(Value::Int(kind.fit(v))),
                    (Value::Int(v), Some(Ty::F64)) if n.kids[0].ty.get() != Some(U64) => {
                        Ok(Value::Float(v as f64))
                    }
                    (Value::Float(v), Some(Ty::F64)) => Ok(Value::Float(v)),
                    (Value::Float(v), Some(Ty::I64)) => Ok(Value::Int(v as i64)),
                    _ => refuse("this conversion cannot be worked out here"),
                }
            }
            Kind::StructLit => self.structure(n, want),
            Kind::Call => refuse(
                "a constant is worked out when the program is compiled, so it cannot call functions",
            ),
            _ => refuse("this cannot be part of a constant"),
        }
    }

    fn all<'n>(
        &self,
        parts: impl Iterator<Item = (&'n Node, Option<Ty>)>,
    ) -> Result<Vec<Value>, (&'n Node, String)> {
        parts.map(|(k, t)| self.value(k, t)).collect()
    }

    /// Whether this is the name of a struct whose fields have none.
    fn is_numbered(&self, name: &str) -> bool {
        let own = self.sigs.find_type(name, self.module);
        own.is_some_and(|own| {
            let variant = self.sigs.variant(&format!("{own}::{}", last_part(own)));
            variant.is_some_and(|(def, _, _)| def.members.len() == 1)
        })
    }

    /// The full name of a variant as it is written in this module.
    fn full(&self, name: &str) -> String {
        match name {
            "some" | "none" => format!("option::{name}"),
            "ok" | "err" => format!("result::{name}"),
            // `Name(1)` of `struct Name(u8);` is a variant of the same name.
            _ if self.is_numbered(name) => {
                let own = self.sigs.find_type(name, self.module).unwrap_or(name);
                format!("{own}::{}", last_part(own))
            }
            _ => match name.rsplit_once("::") {
                Some((owner, variant)) => match self.sigs.find_type(owner, self.module) {
                    Some(owner) => format!("{owner}::{variant}"),
                    None => self.numbered(name),
                },
                None => self.numbered(name),
            },
        }
    }

    /// `Money` of `struct Money(i64);` is the only variant there is.
    fn numbered(&self, name: &str) -> String {
        let of = self.sigs.find_type(name, self.module);
        let def = of.and_then(|of| self.sigs.type_def(of));
        match (of, def.map(|d| (d.is_enum, &d.members[..]))) {
            (Some(of), Some((true, [only]))) if only.name == last_part(of) => {
                format!("{of}::{}", only.name)
            }
            _ => name.to_string(),
        }
    }

    fn name<'n>(&self, n: &'n Node) -> Found<'n> {
        if let Some((_, _, at)) = self.sigs.variant(&self.full(&n.val)) {
            return Ok(Value::Variant(at, Vec::new()));
        }
        let Some((full, c)) = self.sigs.find_constant(&n.val, self.module) else {
            return Err((n, format!("`{}` is not a constant", n.val)));
        };
        let shared = self.shared;
        if let Some(v) = shared.known.borrow().get(&full) {
            self.count(n, size_of(v))?;
            return Ok(v.clone());
        }
        if shared.open.borrow().contains(&full) {
            return Err((n, format!("`{}` depends on itself", n.val)));
        }
        if shared.open.borrow().len() == MAX_DEPTH {
            let why = "this refers to a constant through too many others";
            return Err((n, why.to_string()));
        }
        shared.open.borrow_mut().push(full.clone());
        let inner = Evaluator {
            sigs: self.sigs,
            module: module_of(&full),
            shared,
        };
        let found = inner.value(&c.value, Some(c.ty));
        shared.open.borrow_mut().pop();
        let mut found = found.map_err(|(_, why)| (n, why))?;
        // The library says the greatest one by its two words.
        if let (true, Value::Group(words)) = (c.ty.is_wide(), &found) {
            if let [Value::Int(high), Value::Int(low)] = words[..] {
                found = Value::Wide(u128::from(high as u64) << 64 | u128::from(low as u64));
            }
        }
        shared.known.borrow_mut().insert(full, found.clone());
        Ok(found)
    }

    fn variant<'n>(&self, n: &'n Node, want: Option<Ty>) -> Found<'n> {
        let full = self.full(&n.val);
        let Some((def, _, at)) = self.sigs.variant(&full) else {
            return Err((n, format!("`{}` is not a variant", n.val)));
        };
        let args: &[Ty] = match want {
            Some(Ty::Named(_, args)) => args,
            _ => &[],
        };
        let slots = def.members[at].slots.iter();
        let types = slots.map(|s| Some(self.sigs.filled(s.ty, &def.generics, args)));
        let parts = self.all(n.kids.iter().zip(types))?;
        Ok(Value::Variant(at, parts))
    }

    /// `Name::Variant { name: value, .. }`
    fn named_variant<'n>(&self, n: &'n Node, want: Option<Ty>) -> Found<'n> {
        let full = self.full(&n.val);
        let Some((def, _, at)) = self.sigs.variant(&full) else {
            return Err((n, format!("`{}` is not a variant", n.val)));
        };
        let args: &[Ty] = match want {
            Some(Ty::Named(_, args)) => args,
            _ => &[],
        };
        let mut parts = Vec::new();
        for (name, ty) in def.names_inside(at).iter().zip(def.types_inside(at, args)) {
            let Some(init) = n.kids.iter().find(|i| i.val == *name) else {
                return Err((n, format!("`{name}` is missing")));
            };
            parts.push(self.value(&init.kids[0], Some(ty))?);
        }
        Ok(Value::Variant(at, parts))
    }

    fn structure<'n>(&self, n: &'n Node, want: Option<Ty>) -> Found<'n> {
        if self.sigs.variant(&self.full(&n.val)).is_some() {
            return self.named_variant(n, want);
        }
        let def = self
            .sigs
            .find_type(&n.val, self.module)
            .and_then(|name| self.sigs.type_def(name));
        let Some(def) = def else {
            return Err((n, format!("`{}` is not a struct", n.val)));
        };
        let args: &[Ty] = match want {
            Some(Ty::Named(_, args)) => args,
            _ => &[],
        };
        let mut fields = Vec::with_capacity(def.members.len());
        for m in &def.members {
            let Some(init) = n.kids.iter().find(|i| i.val == m.name) else {
                return Err((n, format!("field `{}` is missing", m.name)));
            };
            let ty = self.sigs.filled(m.slots[0].ty, &def.generics, args);
            fields.push(self.value(&init.kids[0], Some(ty))?);
        }
        Ok(Value::Group(fields))
    }

    fn binary<'n>(&self, n: &'n Node, want: Option<Ty>) -> Found<'n> {
        let op = n.val.as_str();
        let is_short = |n: &Node| n.ty.get() == Some(Ty::F32);
        let hint = match n.kids.iter().any(is_short) {
            true => Some(Ty::F32),
            false => want.filter(|t| t.has_point()),
        };
        let hint = hint.or(want.filter(|t| t.is_wide()));
        let mut left = self.value(&n.kids[0], hint)?;
        let mut right = self.value(&n.kids[1], hint)?;
        // A whole number next to one with a point is meant as one, too.
        match (&left, &right) {
            (Value::Float(_), Value::Int(_)) => right = self.value(&n.kids[1], Some(Ty::F64))?,
            (Value::Int(_), Value::Float(_)) => left = self.value(&n.kids[0], Some(Ty::F64))?,
            // By how many bits a number is moved is one of another type.
            (Value::Wide(_), Value::Int(v)) => right = Value::Wide(i128::from(*v) as u128),
            (Value::Int(_), Value::Wide(v)) => right = Value::Int(*v as i64),
            _ => {}
        }
        let found = match (&left, &right) {
            (Value::Wide(a), Value::Wide(b)) => {
                let b = *b;
                if b == 0 && matches!(op, "/" | "%") {
                    return Err((n, "division by zero".to_string()));
                }
                wide_op(op, *a, b, n.kids[0].ty.get() == Some(I128))
            }
            (Value::Int(a), Value::Int(b)) => {
                if *b == 0 && matches!(op, "/" | "%") {
                    return Err((n, "division by zero".to_string()));
                }
                let kind = |i: usize| match n.kids[i].ty.get() {
                    Some(ty) if ty.is_whole() => ty,
                    _ => Ty::I64,
                };
                let kind = match op {
                    "<<" | ">>" => kind(0),
                    _ => kind(0).with_whole(kind(1)),
                };
                int_op(op, *a, *b, kind).map(|v| match op {
                    "==" | "!=" | "<" | "<=" | ">" | ">=" => Value::Bool(v != 0),
                    _ => Value::Int(v),
                })
            }
            (Value::Float(a), Value::Float(b)) => match op {
                "+" => Some(Value::Float(rounded(hint, a + b))),
                "-" => Some(Value::Float(rounded(hint, a - b))),
                "*" => Some(Value::Float(rounded(hint, a * b))),
                "/" => Some(Value::Float(rounded(hint, a / b))),
                _ => compared(op, a.partial_cmp(b)).map(Value::Bool),
            },
            (Value::Bool(a), Value::Bool(b)) => match op {
                "&&" => Some(Value::Bool(*a && *b)),
                "||" => Some(Value::Bool(*a || *b)),
                _ => compared(op, Some(a.cmp(b))).map(Value::Bool),
            },
            (Value::Text(a), Value::Text(b)) => match op {
                "+" => Some(Value::Text(format!("{a}{b}"))),
                _ => compared(op, Some(a.as_bytes().cmp(b.as_bytes()))).map(Value::Bool),
            },
            _ => None,
        };
        found.ok_or_else(|| (n, format!("`{op}` cannot be worked out here")))
    }
}

/// What `as` makes of a value of type `from`, if one of the types has 128 bits.
fn converted(v: &Value, from: Option<Ty>, to: Ty) -> Option<Value> {
    let is_signed = match from {
        Some(Ty::Int(kind)) => kind.is_signed(),
        Some(Ty::Bool | Ty::Char) => false,
        _ => true,
    };
    let v = match v {
        Value::Wide(v) => *v,
        Value::Int(v) if is_signed => i128::from(*v) as u128,
        Value::Int(v) => u128::from(*v as u64),
        _ => return None,
    };
    let is_negative = from == Some(I128) && v >> 127 != 0;
    match to {
        to if to.is_wide() => Some(Value::Wide(v)),
        _ if !from.is_some_and(Ty::is_wide) => None,
        Ty::F64 if is_negative => Some(Value::Float(v as i128 as f64)),
        Ty::F64 => Some(Value::Float(v as f64)),
        Ty::I64 => Some(Value::Int(v as i64)),
        Ty::Int(kind) => Some(Value::Int(kind.fit(v as i64))),
        _ => None,
    }
}

/// `int_op` for numbers of 128 bits.
fn wide_op(op: &str, a: u128, b: u128, is_signed: bool) -> Option<Value> {
    let (x, y) = (a as i128, b as i128);
    let shift = (b & 127) as u32;
    Some(Value::Wide(match (op, is_signed) {
        ("+", _) => a.wrapping_add(b),
        ("-", _) => a.wrapping_sub(b),
        ("*", _) => a.wrapping_mul(b),
        ("/", true) => x.wrapping_div(y) as u128,
        ("%", true) => x.wrapping_rem(y) as u128,
        ("/", false) => a / b,
        ("%", false) => a % b,
        ("&", _) => a & b,
        ("|", _) => a | b,
        ("^", _) => a ^ b,
        ("<<", _) => a.wrapping_shl(shift),
        (">>", true) => x.wrapping_shr(shift) as u128,
        (">>", false) => a.wrapping_shr(shift),
        (_, true) => return compared(op, x.partial_cmp(&y)).map(Value::Bool),
        (_, false) => return compared(op, a.partial_cmp(&b)).map(Value::Bool),
    }))
}

/// `v` as a number of the type `ty`.
fn rounded(ty: Option<Ty>, v: f64) -> f64 {
    match ty {
        Some(Ty::F32) => f64::from(v as f32),
        _ => v,
    }
}

/// What a comparison says about two values in the given order.
fn compared(op: &str, order: Option<std::cmp::Ordering>) -> Option<bool> {
    use std::cmp::Ordering::{Equal, Greater, Less};
    Some(match op {
        "==" => order == Some(Equal),
        "!=" => order != Some(Equal),
        "<" => order == Some(Less),
        "<=" => matches!(order, Some(Less | Equal)),
        ">" => order == Some(Greater),
        ">=" => matches!(order, Some(Greater | Equal)),
        _ => return None,
    })
}

/// What `a op b` is for whole numbers: they wrap, and a shift counts modulo 64. A
/// comparison is 0 or 1. `None` for a division by zero and other operators.
fn int_op(op: &str, a: i64, b: i64, kind: Ty) -> Option<i64> {
    let shift = (b & 63) as u32;
    let (x, y) = (a as u64, b as u64);
    if kind == U64 {
        // Where a number without a sign makes a difference.
        let found = match op {
            "/" => x.checked_div(y)? as i64,
            "%" => x.checked_rem(y)? as i64,
            ">>" => x.wrapping_shr(shift) as i64,
            "<" => i64::from(x < y),
            "<=" => i64::from(x <= y),
            ">" => i64::from(x > y),
            ">=" => i64::from(x >= y),
            _ => return int_op(op, a, b, Ty::I64),
        };
        return Some(found);
    }
    if let ("<<", Ty::Int(kind)) = (op, kind) {
        return Some(kind.fit(a.wrapping_shl(shift)));
    }
    Some(match op {
        "+" => a.wrapping_add(b),
        "-" => a.wrapping_sub(b),
        "*" => a.wrapping_mul(b),
        "/" if b != 0 => a.wrapping_div(b),
        "%" if b != 0 => a.wrapping_rem(b),
        "&" => a & b,
        "|" => a | b,
        "^" => a ^ b,
        "<<" => a.wrapping_shl(shift),
        ">>" => a.wrapping_shr(shift),
        "==" => i64::from(a == b),
        "!=" => i64::from(a != b),
        "<" => i64::from(a < b),
        "<=" => i64::from(a <= b),
        ">" => i64::from(a > b),
        ">=" => i64::from(a >= b),
        _ => return None,
    })
}
