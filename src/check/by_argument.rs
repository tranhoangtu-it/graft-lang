//! Functions that a type has several of, told apart by what they take: `Even::try_from` for a
//! number and `Even::try_from_string` for a text, which Rust calls by one name. A call says which
//! one it means by its argument, and gets the name of that one.

use crate::ast::{Kind, Node};
use crate::defs::{last_part, Signatures, LIBRARY};
use crate::traits::library_name;
use crate::types::Ty;

use super::calls::could_take;
use super::context::Cx;
use super::Checker;

/// The functions that Rust has a trait with a type argument for.
const APART: [&str; 11] = [
    "try_from",
    "eq",
    "partial_cmp",
    "sum",
    "product",
    "extend",
    "from_iter",
    "as_ref",
    "as_mut",
    "borrow",
    "borrow_mut",
];

/// `Even::try_from` for `Even::try_from_string`, if it is such a function.
pub(crate) fn base_of(full: &str) -> Option<String> {
    let own = last_part(full);
    let one = APART.iter().find(|name| {
        let rest = own.strip_prefix(**name);
        rest.is_some_and(|rest| rest.len() > 1 && rest.starts_with('_'))
    })?;
    let owner = full.strip_suffix(own)?;
    // The module that a function for a type of the library is in says nothing.
    let owner = owner.find('<').map_or(owner, |at| &owner[at..]);
    (!owner.is_empty()).then(|| format!("{owner}{one}"))
}

/// The element of what gives several values.
fn element_of(ty: Ty) -> Option<Ty> {
    ty.element().or(ty.items())
}

/// Whether a value of type `got` is just what the parameter takes.
fn is_exact(param: Ty, got: Ty) -> bool {
    let (param, got) = (param.target(), got.target());
    param == got || element_of(param).is_some() && element_of(param) == element_of(got)
}

fn is_near(param: Ty, got: Ty) -> bool {
    let (param, got) = (param.target(), got.target());
    match (element_of(param), element_of(got)) {
        (Some(p), Some(g)) => could_take(p, g),
        _ => could_take(param, got),
    }
}

impl Signatures {
    /// Whether the program has a function `name` of a type several times.
    fn has_apart(&self, name: &str) -> bool {
        !self.apart.is_empty() && self.apart.keys().any(|full| last_part(full) == name)
    }

    /// The function `name` that a type of the program or of the library would have, whether it
    /// has it or not.
    fn base_for(&self, ty: Ty, name: &str) -> Option<String> {
        match (library_name(ty), ty) {
            (Some(of), _) => Some(format!("{of}::{name}")),
            (_, Ty::Named(of, _)) => Some(format!("{of}::{name}")),
            _ => None,
        }
    }

    /// The function among those of the name `base` whose parameter `at` takes a value of type
    /// `got`. `None` when there is only one anyway or none takes it.
    pub(crate) fn told_apart(&self, base: &str, at: usize, got: Ty) -> Option<&str> {
        let more = self.apart.get(base)?;
        let known = self.fns.get_key_value(base).map(|(full, _)| full);
        let all = || known.into_iter().chain(more);
        let taking = |fits: fn(Ty, Ty) -> bool| {
            all().find(|full| {
                let param = self.fns.get(*full).and_then(|sig| sig.params.get(at));
                param.is_some_and(|p| fits(*p, got))
            })
        };
        taking(is_exact)
            .or_else(|| taking(is_near))
            .map(String::as_str)
    }
}

impl Checker<'_> {
    /// Gives a call of a function that a type has several of the name of the one that is meant.
    /// True when it was another one than what is written.
    pub(super) fn named_apart<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        method: bool,
        cx: &mut Cx<'a>,
    ) -> bool {
        let own = last_part(name);
        if self.sigs.apart.is_empty() || !self.sigs.has_apart(own) {
            return false;
        }
        let (base, at) = match (method, n.kids.len()) {
            (true, 2) => {
                let ty = self.operand_ahead(n, 0, cx);
                let base = ty.and_then(|t| self.sigs.base_for(t.target(), own));
                (base, 1)
            }
            (false, count @ (1 | 2)) => {
                let owner = name.strip_suffix(own).unwrap_or_default();
                let owner = owner.trim_end_matches("::");
                let full = match owner.starts_with('<') {
                    true => Some(owner),
                    false => self.sigs.find_type(owner, cx.module),
                };
                (full.map(|of| format!("{of}::{own}")), count - 1)
            }
            _ => return false,
        };
        let Some(base) = base.filter(|b| self.sigs.apart.contains_key(b)) else {
            return false;
        };
        let Some(got) = self.operand_ahead(n, at, cx) else {
            return false;
        };
        let meant = self.sigs.told_apart(&base, at, got).map(last_part);
        let Some(meant) = meant.filter(|meant| *meant != own).map(str::to_string) else {
            return false;
        };
        let mut better = n.clone();
        better.val = match n.val.rfind(own) {
            Some(from) => format!("{}{meant}{}", &n.val[..from], &n.val[from + own.len()..]),
            None => return false,
        };
        self.say_which(n, &better, own, got, cx);
        true
    }

    fn say_which(&mut self, n: &Node, better: &Node, own: &str, got: Ty, cx: &mut Cx<'_>) {
        let which = last_part(better.val.trim_start_matches('.'));
        let msg = format!(
            "there is more than one `{own}` here, and the one that takes a `{}` is `{which}`",
            got.target().name()
        );
        let fix = self.swap(cx, n, better, format!("call `{which}`"));
        self.error(cx, "E0201", n, msg, Some(fix));
    }

    /// `x.try_into()` for a type that is made of several others.
    pub(super) fn tried_apart(&mut self, n: &Node, to: Ty, from: Ty, cx: &mut Cx<'_>) -> bool {
        let Ty::Named(owner, _) = to else {
            return false;
        };
        let base = format!("{owner}::try_from");
        let Some(meant) = self.sigs.told_apart(&base, 0, from) else {
            return false;
        };
        if meant == base {
            return false;
        }
        let better = Node::new(Kind::Call, meant, vec![n.kids[0].clone()]);
        self.say_which(n, &better, "try_from", from, cx);
        true
    }

    /// `name == "ann"` for an `impl PartialEq<str> for Name`. `at` is the right side among the
    /// children of `n`, which can be a call of `assert_eq`.
    pub(super) fn compared_apart(
        &mut self,
        n: &Node,
        op: &str,
        (left, right): (Ty, Ty),
        cx: &mut Cx<'_>,
    ) -> bool {
        if self.sigs.apart.is_empty() || n.kids.len() < 2 {
            return false;
        }
        let is_equal = matches!(op, "==" | "!=");
        let name = if is_equal { "eq" } else { "partial_cmp" };
        let Some(base) = self.sigs.base_for(left.target(), name) else {
            return false;
        };
        let Some(meant) = self.sigs.told_apart(&base, 1, right).map(last_part) else {
            return false;
        };
        let lent = |k: &Node| match k.kind {
            Kind::Ref => k.clone(),
            _ => Node::new(Kind::Ref, "&", vec![k.clone()]),
        };
        let method = |name: &str, args: Vec<Node>| Node::new(Kind::Call, format!(".{name}"), args);
        let asked = method(meant, vec![n.kids[0].clone(), lent(&n.kids[1])]);
        let better = match op {
            "==" => asked,
            "!=" => Node::new(Kind::Unary, "!", vec![asked]),
            _ => {
                let order = match op {
                    "<" => ".is_lt",
                    "<=" => ".is_le",
                    ">" => ".is_gt",
                    _ => ".is_ge",
                };
                let o = Node::new(Kind::Var, "o", vec![]);
                let body = Node::new(Kind::Block, "", vec![Node::new(Kind::Call, order, vec![o])]);
                let bind = Node::new(Kind::Bind, "o", vec![]);
                let lambda = Node::new(Kind::Lambda, "", vec![bind, body]);
                method("is_some_and", vec![asked, lambda])
            }
        };
        let better = match n.kind {
            Kind::Binary => better,
            _ => {
                let mut args = vec![better];
                args.extend(n.kids[2..].iter().cloned());
                Node::new(Kind::Call, "assert", args)
            }
        };
        let msg = format!(
            "`{op}` is for two values of one type; for a `{}` and a `{}` the program has `{meant}`",
            left.target().name(),
            right.target().name()
        );
        let fix = self.swap(cx, n, &better, format!("compare them with `{meant}`"));
        self.error(cx, "E0201", n, msg, Some(fix));
        true
    }

    /// `<u32>::from(rgb)`: the function of the program that makes a value of a type of the
    /// library, and what the library has where it says nothing of the value.
    pub(super) fn made_of_library<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        let owner = name.strip_suffix("::from").filter(|_| n.kids.len() == 1)?;
        let of = owner.strip_prefix('<')?.strip_suffix('>')?;
        let to = match of {
            "vec" => Ty::Vec(cx.fresh().leak()),
            of => Ty::parse(of)?,
        };
        let got = match self.operand_ahead(n, 0, cx) {
            Some(got) => got,
            None => {
                // The argument has a mistake of its own.
                self.child(n, 0, cx, |c, a, cx| c.peel(a, None, cx));
                return Some(None);
            }
        };
        let meant = self.sigs.conversion(got.target(), to);
        if let Some((full, sig, args)) = meant.map(|(f, s, a)| (f.to_string(), s, a)) {
            for effect in &sig.effects {
                self.need_effect(cx, n, &full, effect);
            }
            let param = sig.params[0].subst(&sig.generics, &args);
            let made = sig.ret.subst(&sig.generics, &args);
            cx.note_target(n, &full, &args);
            self.arguments(n, &[param], None, &[], cx);
            return Some(Some(made));
        }
        let function = match to {
            Ty::String => ".to_string".to_string(),
            Ty::Vec(_) => ".to_vec".to_string(),
            to => format!("to_{}", to.name()),
        };
        let better = Node::new(Kind::Call, function, vec![n.kids[0].clone()]);
        let msg = format!(
            "no `From` of the program makes a `{}` of a `{}`; the library does",
            to.name(),
            got.name()
        );
        let fix = self.swap(cx, n, &better, "call what the library has".to_string());
        self.error(cx, "E0201", n, msg, Some(fix));
        Some(None)
    }

    /// The function of a type that gives what a parameter of type `param` takes: `as_ref` for
    /// an `impl AsRef<[u8]>` of the program.
    pub(super) fn seen_as(&self, got: Ty, param: Ty) -> Option<String> {
        let Ty::Named(..) = got.target() else {
            return None;
        };
        let wanted = param.target();
        let gives = |full: &str| {
            let sig = self.sigs.function(full)?;
            let gives = sig.ret.target();
            let is_it = gives == wanted
                || matches!((gives, wanted), (Ty::Vec(a), Ty::Slice(b, _)) if a == b);
            is_it.then(|| last_part(full).to_string())
        };
        ["as_ref", "borrow"].into_iter().find_map(|name| {
            let full = self.sigs.own_name(got.target(), name)?;
            if full.split("::").next() == Some(LIBRARY) {
                return None;
            }
            let more = self.sigs.apart.get(&full);
            gives(&full).or_else(|| more?.iter().find_map(|f| gives(f)))
        })
    }
}
