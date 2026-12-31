//! What `a + b`, `a += b`, `-a` and `a[i]` are for the types of the program: calls of the
//! functions `add`, `add_assign`, `neg`, `index` and the like. The parts of such an expression
//! are the arguments of the call, so the node itself is the call.

use crate::ast::{Kind, Node};
use crate::defs::{last_part, Signatures};
use crate::traits::library_name;
use crate::types::{Ty, Whole, BUILTIN_TYPES};

use super::calls::{could_take, receiver_module, Callee};
use super::context::Cx;
use super::places::Looked;
use super::Checker;

/// The function that an operator with so many operands calls.
pub(crate) fn function_of(op: &str, operands: usize) -> Option<&'static str> {
    Some(match (op, operands) {
        ("+", 2) => "add",
        ("-", 2) => "sub",
        ("*", 2) => "mul",
        ("/", 2) => "div",
        ("%", 2) => "rem",
        ("&", 2) => "bitand",
        ("|", 2) => "bitor",
        ("^", 2) => "bitxor",
        ("<<", 2) => "shl",
        (">>", 2) => "shr",
        ("-", 1) => "neg",
        ("!", 1) => "not",
        _ => return None,
    })
}

/// Whether a function of this name can be what an operator, or the sum of a list, calls:
/// `add`, `mul_f64`, `add_assign`.
pub(crate) fn is_for_operator(name: &str) -> bool {
    let first = name.split('_').next().unwrap_or(name);
    matches!(
        first,
        "add" | "sub" | "mul" | "div" | "rem" | "neg" | "sum" | "product"
    )
}

/// The function that an operator between two sets stands for: `&a | &b` has what is in either.
fn of_sets(op: &str) -> Option<&'static str> {
    Some(match op {
        "|" => "union",
        "&" => "intersection",
        "-" => "difference",
        "^" => "symmetric_difference",
        _ => return None,
    })
}

/// Whether the node is an element that a function of the program gives: `index`, `index_mut`, or
/// one for another type of index, such as `index_mut_string`.
pub(crate) fn is_own_element(n: &Node) -> bool {
    let is_function = |full: &str| {
        let own = last_part(full).strip_prefix("index");
        own.is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
    };
    n.kind == Kind::Index && matches!(n.target.get(), Some(Ty::Named(full, _)) if is_function(full))
}

/// Whether the node is a statement `a += b`, or the value of one, that calls a function.
pub(crate) fn assigns_itself(n: &Node) -> bool {
    matches!(n.target.get(), Some(Ty::Named(full, _)) if full.ends_with("_assign"))
}

/// The type of the program that has functions of its own.
fn own_type(ty: Ty) -> Option<&'static str> {
    match ty.target() {
        Ty::Named(name, _) if !BUILTIN_TYPES.contains(&name) => Some(name),
        _ => None,
    }
}

impl<'s> Checker<'s> {
    /// Calls the function that an operator stands for. Types that are written around it, as in
    /// `lists[(0, 0)].iter().sum::<i32>()`, are for the call there.
    fn call_operator<'a>(
        &mut self,
        n: &'a Node,
        function: &str,
        callee: Callee<'s>,
        first: Option<Looked>,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let around = cx.type_args.take();
        let ty = self.call_function(n, function, callee, first, want, cx);
        cx.type_args = around;
        ty
    }

    fn own_callee(&self, full: String) -> Option<Callee<'s>> {
        let sigs: &'s Signatures = self.sigs;
        let full = sigs.placed(&full)?.to_string();
        let sig = sigs.function(&full)?;
        Some(Callee {
            full,
            sig,
            fits: true,
            of: None,
        })
    }

    /// `a + b` and `-a` for a type of the program that has a function `add` or `neg`. `None`
    /// when it has none.
    pub(super) fn own_operator<'a>(
        &mut self,
        n: &'a Node,
        first: &Looked,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        let ty = cx.resolve(first.ty);
        if let Ty::Named(set @ ("set" | "BTreeSet"), _) = ty.target() {
            let function = of_sets(&n.val).filter(|_| n.kids.len() == 2)?;
            let callee = self.own_callee(format!("std::{set}::{function}"))?;
            return Some(self.call_function(n, function, callee, Some(first.clone()), want, cx));
        }
        let function = function_of(&n.val, n.kids.len())?;
        let name = own_type(ty)?;
        // `moment - duration`, beside `moment - moment`.
        if (name, function) == ("std::Instant", "sub")
            && self.operand_ahead(n, 1, cx) == Some(Ty::named("std::Duration"))
        {
            let callee = self.own_callee("std::Instant::sub_duration".to_string())?;
            return Some(self.call_function(n, function, callee, Some(first.clone()), want, cx));
        }
        let callee = self.by_operand(n, format!("{name}::{function}"), cx)?;
        Some(self.call_operator(n, function, callee, Some(first.clone()), want, cx))
    }

    /// The function `full`, or one of those that do the same for another type on the right side,
    /// as `mul_f64` does.
    fn by_operand<'a>(&mut self, n: &'a Node, full: String, cx: &mut Cx<'a>) -> Option<Callee<'s>> {
        let sigs: &'s Signatures = self.sigs;
        let others: Vec<&str> = match n.kids.len() {
            2 => sigs.with_operand(&full),
            _ => Vec::new(),
        };
        if others.is_empty() {
            return self.own_callee(full);
        }
        let got = self.operand_ahead(n, 1, cx);
        let of = |full: &str| {
            Some((
                sigs.function(full)?.params.get(1)?.target(),
                full.to_string(),
            ))
        };
        let first = sigs.placed(&full).unwrap_or(&full);
        let all: Vec<(Ty, String)> = std::iter::once(first)
            .chain(others)
            .filter_map(of)
            .collect();
        let got = got.unwrap_or(Ty::Infer(0));
        let found = all.iter().find(|(p, _)| *p == got);
        let found = found.or_else(|| all.iter().find(|(p, _)| could_take(*p, got)));
        self.own_callee(found.map_or(full, |(_, name)| name.clone()))
    }

    /// The type of an operand that is looked at once more later.
    pub(super) fn operand_ahead<'a>(
        &mut self,
        n: &'a Node,
        at: usize,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let flow = cx.flow.clone();
        let before = self.diags.len();
        let looked = self.child(n, at, cx, |c, x, cx| c.peel(x, None, cx));
        self.diags.truncate(before);
        cx.flow = flow;
        looked.map(|l| cx.resolve(l.ty))
    }

    /// `2.0 * v`, for which the program says something about `f64`.
    pub(super) fn operator_of_number<'a>(
        &mut self,
        n: &'a Node,
        left: &Looked,
        right: Ty,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        let of = own_type(right)?;
        let function = function_of(&n.val, 2)?;
        let ty = cx.resolve(left.ty);
        if (of, function) == ("std::Duration", "mul") && ty.is_whole() {
            let callee = self.own_callee("std::Duration::times".to_string())?;
            return Some(self.call_function(n, function, callee, None, want, cx));
        }
        let wholes = ["i64", "i32", "u8", "u16", "u32", "u64", "i8", "i16"];
        let of_name = |name: &str| Whole::of_name(name).map_or(Ty::I64, Ty::Int);
        // A literal is of any type that there is something for.
        let mut kinds = vec![ty];
        match ty {
            Ty::F64 => kinds.push(Ty::F32),
            ty if ty.is_whole() => kinds.extend(wholes.map(of_name)),
            _ => return None,
        }
        let fulls = kinds.into_iter().filter_map(library_name);
        let mut found = fulls.filter_map(|of| {
            let full = format!("{of}::{function}");
            let known = self.sigs.placed(&full).is_some();
            known.then_some(full)
        });
        let full = found.next()?;
        drop(found);
        let callee = self.by_operand(n, full, cx)?;
        Some(self.call_operator(n, function, callee, None, want, cx))
    }

    /// `x += value`, where the type of `x` has a function `add_assign`. `n` has both as its
    /// parts, and `first` is what looking at `x` found.
    pub(super) fn own_assignment<'a>(
        &mut self,
        n: &'a Node,
        ty: Ty,
        first: Option<Looked>,
        cx: &mut Cx<'a>,
    ) -> bool {
        let Some(name) = own_type(ty) else {
            return false;
        };
        let Some(function) = function_of(&n.val, 2) else {
            return false;
        };
        let function = format!("{function}_assign");
        // Inside of `add_assign` itself, `*self = *self + other` is what says how that is done:
        // there `+` is the function `add`, and to call `add_assign` again would never end.
        let itself = cx.f.val.strip_suffix(&function);
        let type_of = |own: &str| {
            own.strip_suffix("::")
                .map(|t| t.rsplit("::").next() == name.rsplit("::").next())
        };
        if itself.and_then(type_of) == Some(true) {
            return false;
        }
        let Some(callee) = self.by_operand(n, format!("{name}::{function}"), cx) else {
            return false;
        };
        self.call_operator(n, &function, callee, first, None, cx);
        cx.note(n, Ty::Unit);
        true
    }

    /// `list.sum()` for values of a type of the program that says what their sum is.
    pub(super) fn own_total<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        first: &Looked,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        if !matches!(name, "sum" | "product") || n.kids.len() != 1 {
            return None;
        }
        let list = cx.resolve(first.ty);
        let elem = cx.resolve(list.element()?);
        // `impl Sum<&Line> for Cents`: what the total is says who makes it.
        let wanted = want.and_then(|t| own_type(cx.resolve(t)));
        let wanted = wanted.filter(|w| Some(*w) != own_type(elem));
        if let Some(full) = wanted.and_then(|w| {
            let base = format!("{w}::{name}");
            let several = self.sigs.told_apart(&base, 0, list).map(str::to_string);
            several.or_else(|| self.sigs.function(&base).map(|_| base))
        }) {
            let callee = self.own_callee(full)?;
            return Some(self.call_function(n, name, callee, Some(first.clone()), None, cx));
        }
        let base = format!("{}::{name}", own_type(elem)?);
        let several = self.sigs.told_apart(&base, 0, list).map(str::to_string);
        let callee = self.own_callee(several.unwrap_or(base))?;
        Some(self.call_function(n, name, callee, Some(first.clone()), None, cx))
    }

    /// `base[index]` for a type of the program with a function `index`. `None` when it has none.
    pub(super) fn own_element<'a>(
        &mut self,
        n: &'a Node,
        base: &Looked,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Looked>> {
        let name = own_type(cx.resolve(base.ty))?;
        let changes = self.is_changed_here(n, cx);
        let mut full = format!("{name}::index_mut");
        if !changes || self.sigs.placed(&full).is_none() {
            full = format!("{name}::index");
        }
        let callee = self.by_operand(n, full, cx)?;
        let ret = self.call_operator(n, "index", callee, Some(base.clone()), None, cx);
        Some(ret.map(Looked::made))
    }

    /// Whether the place that the current node is, or a part of it, is changed by what is
    /// around it.
    pub(super) fn is_changed_here(&self, n: &Node, cx: &Cx<'_>) -> bool {
        let mut around = Vec::new();
        let mut at = cx.f;
        for (_, i) in &cx.path {
            around.push((at, *i));
            match at.kids.get(*i) {
                Some(next) => at = next,
                None => return false,
            }
        }
        if !std::ptr::eq(at, n) {
            return false;
        }
        for (parent, i) in around.into_iter().rev() {
            match parent.kind {
                Kind::Index | Kind::Field if i == 0 => {}
                Kind::AssignIndex => return i == 0,
                Kind::AssignTuple => return i + 1 < parent.kids.len(),
                Kind::Ref => return parent.val == "&mut",
                Kind::Call if i == 0 && parent.val.starts_with('.') => {
                    // `take` of an `option`, or of a set with a value. The one that is given a
                    // number says how many of them.
                    if parent.val == ".take" {
                        return parent.kids.get(1).is_none_or(|x| x.kind != Kind::Int);
                    }
                    let of = n.ty.get().map(Ty::target);
                    return self.changes_receiver(&parent.val[1..], parent.kids.len(), of);
                }
                _ => return false,
            }
        }
        false
    }

    /// Whether a function called after a dot with `count` arguments can change the first of
    /// them. The type of that is not known yet, so any function of the name counts.
    pub(super) fn changes_receiver(&self, name: &str, count: usize, of: Option<Ty>) -> bool {
        const LISTS: [&str; 9] = [
            "vec",
            "string",
            "map",
            "set",
            "deque",
            "BTreeMap",
            "BTreeSet",
            "option",
            "BinaryHeap",
        ];
        let is_changed = |full: &str| {
            let sig = self.sigs.function(full);
            let params = sig.map_or(&[][..], |s| &s.params);
            let first = params.first().filter(|_| params.len() == count);
            matches!(first, Some(Ty::Ref(_, true) | Ty::Slice(_, true)))
        };

        let of_library = of.and_then(receiver_module).map(|m| vec![m]);
        let modules = of_library.unwrap_or(LISTS.to_vec());
        let name = super::foreign::same(name, count, true).unwrap_or(name);
        modules
            .iter()
            .any(|m| is_changed(&format!("std::{m}::{name}")))
            || self.sigs.with_name(name).into_iter().any(is_changed)
    }
}
