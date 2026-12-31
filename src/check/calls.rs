//! Calls: which function a name means for its arguments, what the parameters
//! take, and that no borrow made for a call can be disturbed by its other
//! arguments.

use crate::ast::{Kind, Node, TAKE_SOME};
use crate::defs::{
    can_be_own, is_builtin, module_of, without_types, FnSig, Signatures, RESERVED_PREFIX,
};
use crate::printer::print_snippet;
use crate::projected::has_following;
use crate::streams::{BUF_READ, READ};
use crate::suggest::suggest;
use crate::types::{Ty, BIG, BUILTIN_TYPES, I128, LEN, ORDERING, RANGE, U64};

use super::context::{overlap, Cx};
use super::conversions::becomes_error;
use super::places::{Looked, Movable, Spot};
use super::variants::Variant;
use super::{foreign, short_floats, Checker};

/// How many bytes a character literal takes in a string, if it is more than one.
pub(super) fn bytes_of_character(n: &Node) -> Option<usize> {
    let c = n.val.chars().next().filter(|_| n.kind == Kind::Char)?;
    Some(c.len_utf8()).filter(|size| *size > 1)
}

/// A borrow of part of a variable that was made for the current call.
struct Lent {
    arg: usize,
    var: usize,
    path: String,
    mutable: bool,
}

/// What the parameters of the function being called are.
pub(super) struct Callee<'s> {
    pub(super) full: String,
    pub(super) sig: &'s FnSig,
    /// Whether it takes what it is called with, going by the first argument.
    pub(super) fits: bool,
    /// For a function of a trait, the type that has it and the trait with its type arguments.
    pub(super) of: Option<(Ty, Ty)>,
}

/// Which argument of a function for texts says what to look for, where that need not be a
/// text.
fn pattern_at(function: &str) -> Option<usize> {
    let name = function.strip_prefix("std::string::")?;
    let at = PATTERNS.iter().find(|(known, _)| *known == name)?.1;
    Some(at)
}

/// The functions of a text that look for something in it, and which argument says for what.
/// The library has each of them three times: for a text, and with `_where` and `_any` after
/// the name for a function and for a list of characters.
const PATTERNS: [(&str, usize); 26] = [
    ("contains", 1),
    ("starts_with", 1),
    ("ends_with", 1),
    ("index_of", 1),
    ("rfind", 1),
    ("count", 1),
    ("split", 1),
    ("rsplit", 1),
    ("split_inclusive", 1),
    ("split_terminator", 1),
    ("rsplit_terminator", 1),
    ("splitn", 2),
    ("rsplitn", 2),
    ("split_once", 1),
    ("rsplit_once", 1),
    ("matches", 1),
    ("rmatches", 1),
    ("match_indices", 1),
    ("rmatch_indices", 1),
    ("trim_matches", 1),
    ("trim_start_matches", 1),
    ("trim_end_matches", 1),
    ("strip_prefix", 1),
    ("strip_suffix", 1),
    ("replace", 1),
    ("replacen", 1),
];

/// The library keeps functions for one kind of value in a module named after it.
pub(super) fn receiver_module(ty: Ty) -> Option<&'static str> {
    Some(match ty {
        Ty::Vec(_) | Ty::Arr(..) | Ty::Slice(..) => "vec",
        Ty::String => "string",
        Ty::I64 | Ty::Unkinded(_) => "i64",
        Ty::Int(kind) => kind.module(),
        Ty::F64 => "f64",
        Ty::F32 => "f32",
        Ty::Char => "char",
        Ty::Bool => "bool",
        Ty::Named(name, _) if BUILTIN_TYPES.contains(&name) => name,
        _ => return None,
    })
}

/// Whether a function of whole numbers says what happens where the result would leave the range
/// of the kind. Of a length these are the ones of a number without a sign; every other
/// function takes it as the `i64` that it is for the operators.
fn leaves_range(name: &str) -> bool {
    const FIRST: [&str; 5] = [
        "checked_",
        "saturating_",
        "wrapping_",
        "overflowing_",
        "rotate_",
    ];
    FIRST.iter().any(|first| name.starts_with(first))
        || matches!(name, "abs_diff" | "reverse_bits" | "swap_bytes")
}

/// Whether the result of such a function starts over from the other end, so that it shows
/// as the `u64` it is. What stops, or is `none`, stays a length.
fn starts_over(name: &str) -> bool {
    !["checked_", "saturating_"]
        .iter()
        .any(|first| name.starts_with(first))
        && name != "abs_diff"
}

/// Whether what a function of numbers without a sign says about a length is a length again.
fn stays_length(full: &str) -> bool {
    let name = full.strip_prefix("std::u64::");
    name.is_some_and(|name| !starts_over(name))
}

/// Where to look for a function that the module of a type does not have: any collection
/// can be looked at as a list, and a character is a number.
fn wider_module(ty: Ty) -> Option<&'static str> {
    match ty {
        Ty::Char | Ty::Int(_) => Some("i64"),
        ty => ty.items().map(|_| "vec"),
    }
}

/// The module of the program a type is declared in, unless that is the root.
fn module_of_type(ty: Ty) -> Option<&'static str> {
    match ty {
        Ty::Named(name, _) => Some(module_of(name)).filter(|m| !m.is_empty()),
        _ => None,
    }
}

/// Whether a parameter is only read from or written to: nothing else of the function is of its
/// type, so nothing can take the place of what is there.
fn only_streams(sig: &FnSig, param: Ty) -> bool {
    let of = param.target();
    let has = |t: &Ty| t.any(&mut |t| t == of);
    let is_one = |(i, bound): &(usize, Ty)| {
        Ty::Param(sig.generics[*i]) == of
            && matches!(bound, Ty::Dyn(name, _) if crate::streams::is_of_streams(name))
    };
    let count = sig
        .params
        .iter()
        .chain([&sig.ret])
        .filter(|t| has(t))
        .count();
    count == 1 && sig.bounds.iter().any(is_one)
}

/// Whether a value of type `got` could be handed to a parameter of type `param`,
/// going by the outermost part only.
pub(super) fn could_take(param: Ty, got: Ty) -> bool {
    match (param.target(), got) {
        (Ty::Param(_) | Ty::Infer(_), _) | (_, Ty::Infer(_)) => true,
        (Ty::Slice(_, mutable), g) => g.element().is_some() || !mutable && g.items().is_some(),
        (want, has) if has.is_whole() && (want.is_whole() || want.has_point()) => true,
        // One of 128 bits takes a literal, and for anything else the error says what to write.
        (want, has) if has.is_whole() && want.is_wide() => true,
        (want, Ty::Char) if want.is_whole() => true,
        (Ty::Named(a, _), Ty::Named(b, _)) => a == b,
        (Ty::Vec(_), Ty::Vec(_)) | (Ty::Fn(..), Ty::Fn(..)) => true,
        (a, b) => a == b,
    }
}

/// Whether the values of a range or a set can be a list for the parameter, as an iterator over
/// them is for `it: impl Iterator<Item = i32>`.
fn takes_list_of(param: Ty, got: Ty) -> bool {
    matches!(param.target(), Ty::Vec(_)) && got.items().is_some()
}

/// Whether it is a map, or what leads to one.
fn is_map(ty: Ty, cx: &Cx<'_>) -> bool {
    let mut ty = cx.resolve(ty);
    while let Some((inner, _)) = ty.behind() {
        ty = cx.resolve(inner);
    }
    matches!(ty, Ty::Named("map" | "BTreeMap", _))
}

/// Whether a call says that the library is meant: `std::max(a, b)`, or `i64::max(a, b)` for a
/// function `name` that `i64` has not got from the program.
fn names_library(written: &str, name: &str) -> bool {
    let written = written.trim_start_matches('.');
    let written = written.split_once("::<").map_or(written, |(name, _)| name);
    written.split_once("::").is_some_and(|(owner, last)| {
        last == name && (owner == crate::defs::LIBRARY || BUILTIN_TYPES.contains(&owner))
    })
}

impl<'s> Checker<'s> {
    /// Whether a value is of a type of the library, which says what a call with a dot means.
    fn is_of_library(&self, ty: Ty) -> bool {
        receiver_module(ty).is_some()
            || matches!(ty, Ty::Named(name, _) if self.sigs.is_library_type(name))
    }

    /// `list.into_iter()` before a function. The list stays as it is and `into_iter` says
    /// nothing, unless something happens at the end of each element: in Rust that is after
    /// each round, so the chain takes one after the other out of the list then.
    fn one_by_one<'a>(&mut self, n: &'a Node, cx: &mut Cx<'a>) -> Option<Ty> {
        let looked = self.child(n, 0, cx, |c, x, cx| c.look(x, None, cx))?;
        let ty = cx.resolve(looked.ty);
        let elem = ty.element().or(ty.items());
        // The other list of a `zip` or a `chain`, whatever is in it.
        let is_beside = matches!(cx.path.last(), Some((Kind::Call, at)) if *at > 0);
        let shows = |e: &Ty| self.sigs.shows_end(*e) || self.sigs.counted_in(*e).is_some();
        let elem = elem.filter(|e| is_beside || shows(e));
        let is_own = |spot: &Spot| spot.movable == Movable::Yes;
        let is_lent = !looked.spot.as_ref().is_none_or(is_own);
        // `let mut it = list.into_iter().map(f);` is asked for one value after the other,
        // whatever is in the list.
        let mut around = cx.path.iter().rev();
        let kept = around.find(|(kind, at)| (*kind, *at) != (Kind::Call, 0));
        let is_kept = kept == Some(&(Kind::LetMut, 1));
        let elem = elem.or(ty.element().filter(|_| is_kept));
        if is_beside && (is_lent || !matches!(ty, Ty::Vec(_))) {
            self.child(n, 0, cx, |c, x, cx| c.take(x, &looked, None, cx));
            cx.note_target(n, super::SAME, &[]);
            return Some(ty);
        }
        if let (Ty::Vec(_), Some(_), false) = (ty, elem, is_lent) {
            let sigs: &'s Signatures = self.sigs;
            let full = "std::iter::of_list".to_string();
            let callee = Callee {
                sig: sigs.function(&full)?,
                full,
                fits: true,
                of: None,
            };
            return self.call_function(n, "into_iter", callee, Some(looked), None, cx);
        }
        match elem.filter(|_| !is_lent) {
            Some(ends) => {
                let msg = format!(
                    "a `{}` has a function `drop`, and when each of them goes away can matter; write a loop: `for x in {} {{ .. }}`",
                    ends.name(),
                    print_snippet(&n.kids[0])
                );
                self.error(cx, "E0602", n, msg, None);
            }
            None => {
                let fix = self.swap(cx, n, &n.kids[0], "leave out `into_iter`".to_string());
                let msg = "a list goes through its elements by itself".to_string();
                self.error(cx, "E0604", n, msg, Some(fix));
            }
        }
        Some(ty)
    }

    pub(super) fn call<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        // The types written at the call that this one is an argument of are for that one.
        let around = cx.type_args.take();
        let ty = self.call_alone(n, want, cx);
        cx.type_args = around;
        ty
    }

    fn call_alone<'a>(&mut self, n: &'a Node, want: Option<Ty>, cx: &mut Cx<'a>) -> Option<Ty> {
        let method = n.val.starts_with('.');
        let (written, types) = without_types(&n.val);
        let plain = crate::defs::without_trait(written)
            .filter(|_| self.sigs.find_function(written, cx.module).is_none());
        let written = plain.as_deref().unwrap_or(written);
        cx.type_args = types.map(|t| self.written_types(n, t, cx));
        let written = match n.val == TAKE_SOME {
            true => "take",
            false => written.trim_start_matches('.'),
        };
        if n.val == crate::ast::ONE_BY_ONE {
            return self.one_by_one(n, cx);
        }
        if n.val == crate::ast::AS_REF {
            return self.left_there(n, want, cx).map(|l| l.ty);
        }
        // `T::max(a, b)` for a type parameter `T` is `max(a, b)`, which is there for any type,
        // unless a trait of the program gives `T` a function of that name.
        let written = match self.of_param(written, cx) {
            Some((param, any @ ("max" | "min" | "clamp" | "cmp" | "partial_cmp")))
                if self.function_by_trait(param, any, cx).is_none() =>
            {
                any
            }
            _ => written,
        };
        if let Some((param, function)) = self.of_param(written, cx) {
            // `T::new(a)` for a type parameter `T`.
            let sigs: &'s Signatures = self.sigs;
            let found = self.function_by_trait(param, function, cx);
            let found = found.and_then(|(full, of)| Some((sigs.function(&full)?, full, of)));
            let Some((sig, full, of)) = found else {
                if function == "default" && n.kids.is_empty() {
                    let full = "std::empty".to_string();
                    let callee = Callee {
                        sig: sigs.function(&full)?,
                        full,
                        fits: true,
                        of: None,
                    };
                    return self.call_function(n, "empty", callee, None, Some(param), cx);
                }
                if function == "from" && n.kids.len() == 1 {
                    // `T::from(2)`: what that is follows from the type that `T` stands for.
                    self.child(n, 0, cx, |c, x, cx| c.value(x, None, cx))?;
                    cx.note_target(n, super::MADE_FROM, &[param]);
                    return Some(param);
                }
                if function == "from_str" && n.kids.len() == 1 {
                    // `text.parse::<T>()`
                    let full = "std::string::parse".to_string();
                    let callee = Callee {
                        sig: sigs.function(&full)?,
                        full,
                        fits: true,
                        of: None,
                    };
                    cx.type_args = Some(vec![param, cx.fresh()]);
                    return self.call_function(n, function, callee, None, want, cx);
                }
                self.unknown_function(n, function, true, None, cx);
                // What another type has under this name is not what was meant.
                if let Some(d) = self.diags.last_mut() {
                    d.fix = d.fix.take().map(crate::diag::Fix::guess);
                }
                return None;
            };
            let callee = Callee {
                full,
                sig,
                fits: true,
                of: Some((param, of)),
            };
            return self.call_function(n, function, callee, None, want, cx);
        }
        if method && !self.sigs.leads.is_empty() && self.led_on(n, written, cx) {
            return None;
        }
        if !self.sigs.apart.is_empty() && self.named_apart(n, written, method, cx) {
            return None;
        }
        if written.starts_with('<') && written.ends_with(">::from") {
            if let Some(made) = self.made_of_library(n, written, cx) {
                return made;
            }
        }
        if written.ends_with("::try_from") {
            if let Some(made) = self.tried_wide(n, written, cx) {
                return made;
            }
        }
        if method && written == "contains" && n.kids.len() == 2 {
            self.asked_of_range(n, cx)?;
        }
        // `std::max(a, b)` is what the library has, whatever the program calls `max`.
        let written = match written.strip_prefix("std::") {
            Some(rest) if !rest.contains("::") && self.sigs.function(written).is_none() => rest,
            _ => written,
        };
        // `i64::max(a, b)` is `max(a, b)`, which is there for any type.
        let whole_name = written;
        let written = match written.split_once("::") {
            Some((owner, last))
                if BUILTIN_TYPES.contains(&owner)
                    && self.sigs.find_function(written, cx.module).is_none()
                    && self
                        .find_variant(written, cx.module)
                        .is_none_or(|v| v.at.is_none()) =>
            {
                last
            }
            _ => written,
        };
        // A program may have a function of its own by that name, and so may a type of it.
        let same = foreign::same(written, n.kids.len(), method);
        let mut looked = None;
        if whole_name.len() > written.len() && !n.kids.is_empty() {
            looked = self.of_wide_owner(n, whole_name, cx)?;
        }
        if method && same.is_some() {
            let first = self.child(n, 0, cx, |c, a, cx| c.peel(a, None, cx))?;
            looked = Some(self.as_position(first, written, cx));
        }
        let has_own = looked.as_ref().is_some_and(|l| {
            let mut ty = cx.resolve(l.ty);
            // It can be a function of what an `Arc` or a lock leads to.
            while let Some((inner, _)) = ty.behind() {
                ty = cx.resolve(inner);
            }
            self.sigs.has_own(ty, written) && !self.is_by_itself(n, ty, cx)
                || self.function_by_trait(ty, written, cx).is_some()
        });
        // With a dot, a value of the library has what the library says, under the name it has
        // here: no function of the program is called that way in Rust.
        let of_library = looked
            .as_ref()
            .is_some_and(|l| !self.sigs.runtime && self.is_of_library(cx.resolve(l.ty)));
        let names_library = !self.sigs.runtime && names_library(&n.val, written);
        let name = match same {
            _ if has_own => written,
            // `let count = |s: &str| ..; count(text)`
            Some(_) if !method && !names_library && cx.callable(written).is_some() => written,
            Some(known) if method && (is_builtin(known) || of_library) => known,
            Some(known) if names_library || !self.is_declared(written, cx.module) => known,
            _ => written,
        };
        if !method && !names_library {
            if let Some((var, ty)) = cx.callable(name) {
                let once = ty.called_once();
                if let Ty::Fn(params, ret) = once.unwrap_or(ty) {
                    cx.note_look(var, "");
                    cx.has_values = true;
                    // One that was kept somewhere may print or change something, which nobody
                    // sees here. What a parameter does is known where the function is called.
                    let is_param = cx.f.kids.first().is_some_and(|all| {
                        all.kind == Kind::Params && all.kids.iter().any(|p| p.val == name)
                    });
                    cx.acts |= !is_param && !Self::only_gives(name, cx);
                    self.count(n, name, params.len(), cx)?;
                    if once.is_some() {
                        self.used_up(n, var, ty, cx);
                    }
                    let kept = self.kept_lambdas(n, params, *ret, cx);
                    self.arguments(n, params, None, &kept, cx);
                    Self::note_lent(*ret, cx);
                    return Some(*ret);
                }
            }
        }
        if (can_be_own(name) || method && is_builtin(name)) && !n.kids.is_empty() {
            let looked = match looked.take() {
                Some(known) => known,
                None => self.child(n, 0, cx, |c, a, cx| c.peel(a, None, cx))?,
            };
            let looked = self.as_position(looked, name, cx);
            // `fn walk(node: &Rc<Node>)` wants what is shared itself.
            let named = self.sigs.find_function(name, cx.module).filter(|_| !method);
            let first = named.and_then(|(_, f)| f.params.first().copied());
            let looked = match first.filter(|p| p.target().handle().is_some()) {
                _ if name == "clone" => looked,
                None => self.through(&n.kids[0], looked, cx),
                handle => self.as_wanted(&n.kids[0], looked, handle, cx),
            };
            let own = self.resolve_callee(n, name, method, Some(&looked), cx);
            let got = cx.resolve(looked.ty);
            let is_own = |c: &Callee<'_>| {
                let first = c.sig.params.first();
                first.is_some_and(|p| could_take(*p, got) || takes_list_of(*p, got))
            };
            let has_own =
                |c: &Callee<'_>| c.of.is_some() || matches!(got, Ty::Named(..) | Ty::Dyn(..));
            if let Some(callee) = own.filter(is_own).filter(has_own) {
                return self.call_function(n, name, callee, Some(looked), want, cx);
            }
            cx.peeled = Some(looked);
        }
        if is_builtin(name) {
            if let Some(result) = self.special(n, name, want, cx) {
                return result;
            }
        }

        if name.ends_with("::from") && self.sigs.find_function(name, cx.module).is_none() {
            if let Some(made) = self.made_from(n, name, want, cx) {
                return made;
            }
        }
        if !method {
            let found = self.find_variant(name, cx.module);
            // `Shape::unit()` can be a function of the type as well.
            let is_function =
                |v: &Variant| v.at.is_none() && self.sigs.find_function(name, cx.module).is_some();
            if let Some(found) = found.filter(|v| !is_function(v)) {
                return self.make_variant(n, found, want, cx);
            }
        }
        let name = match (name, want.map(Ty::target)) {
            ("new_map", Some(Ty::Named("BTreeMap", _))) => "new_btree_map",
            ("new_set", Some(Ty::Named("BTreeSet", _))) => "new_btree_set",
            _ => name,
        };
        if method && name == "into" && n.kids.len() == 1 {
            return self.wanted_of(n, want, cx);
        }
        // The first argument decides between functions of the same name.
        let first = if let Some(looked) = looked {
            Some(self.receiver(&n.kids[0], name, looked, cx))
        } else if n.kids.is_empty() || !(method || self.is_overloaded(name)) {
            None
        } else {
            // One of the program can want a list of values that become a `dyn`.
            let own = self.sigs.find_function(name, cx.module).filter(|_| !method);
            let want = own.and_then(|(_, f)| f.params.first().copied());
            // And what is shared is not to be looked through for one that wants it itself.
            let is_told = |t: Ty| matches!(t, Ty::Dyn(..)) || t.handle().is_some();
            let want = want.filter(|t| t.any(&mut |t| is_told(t)));
            let want = want.map(|t| match t.target() {
                Ty::Slice(e, _) => Ty::Vec(e),
                t => t,
            });
            let looked = self.child(n, 0, cx, |c, a, cx| c.peel(a, want, cx))?;
            let looked = self.as_position(looked, name, cx);
            Some(match want.filter(|t| t.handle().is_some()) {
                None => self.receiver(&n.kids[0], name, looked, cx),
                handle => self.as_wanted(&n.kids[0], looked, handle, cx),
            })
        };
        let of_map = first.as_ref().is_some_and(|l| is_map(l.ty, cx));
        let is_place = matches!(
            name,
            "element_positions" | "place_at" | "first_mut" | "last_mut" | "find_mut"
        );
        if method && is_place && of_map {
            self.error(cx, "E0407", n, crate::parser::BY_KEYS.to_string(), None);
            return None;
        }
        // `groups[key].push(x)` for a new map: what is added to at the end is a list.
        if let Some(open @ Ty::Infer(_)) = first.as_ref().map(|l| cx.resolve(l.ty)) {
            let elem = cx.fresh();
            let list = match name {
                "push" => Some(Ty::Vec(elem.leak())),
                "push_back" | "push_front" => Some(Ty::with_args("deque", &[elem])),
                _ => None,
            };
            if let Some(list) = list {
                cx.unify(open, list);
            }
        }
        if let Some(found) = first
            .as_ref()
            .and_then(|l| self.own_total(n, name, l, want, cx))
        {
            return found;
        }
        let name = self.by_receiver(n, name, first.as_ref(), cx)?;
        let found = self.resolve_callee(n, name, method, first.as_ref(), cx);
        // The same for what the library has under another name.
        let of_library =
            |c: &Callee<'_>| c.fits && c.full.split("::").next() == Some(crate::defs::LIBRARY);
        let known = same.filter(|k| method && *k != name && !has_own);
        let known = known.and_then(|k| self.resolve_callee(n, k, method, first.as_ref(), cx));
        let found = match known {
            Some(known) if of_library(&known) && !found.as_ref().is_some_and(of_library) => {
                Some(known)
            }
            _ => found,
        };
        // What Rust calls the same for one kind of value has another name here.
        let other = match name {
            "find" => Some("index_of"),
            "next" => Some("pop_front"),
            "peek" => Some("front"),
            _ => None,
        };
        // With a dot, a value of the library has the library's, not a `find` of the program.
        let of_value = first
            .as_ref()
            .is_some_and(|l| method && !self.sigs.runtime && self.is_of_library(cx.resolve(l.ty)));
        let known = |c: &Callee<'_>| {
            (c.fits || first.is_none()) && (!of_value || of_library(c) || c.of.is_some())
        };
        let found = match other.filter(|_| !found.as_ref().is_some_and(known)) {
            Some(other) => self
                .resolve_callee(n, other, method, first.as_ref(), cx)
                .filter(|c| c.fits)
                .or(found),
            None => found,
        };
        if found.is_none() && n.kids.is_empty() {
            // `Name::default()` of a type that has nothing of its own to say about it.
            let of = name.strip_suffix("::default");
            if let Some(ty) = of.and_then(|of| self.sigs.find_type(of, cx.module)) {
                let args: Vec<Ty> = match self.sigs.type_def(ty) {
                    Some(def) => def.generics.iter().map(|_| cx.fresh()).collect(),
                    None => Vec::new(),
                };
                let sigs: &'s Signatures = self.sigs;
                let full = "std::empty".to_string();
                let sig = sigs.function(&full)?;
                let callee = Callee {
                    full,
                    sig,
                    fits: true,
                    of: None,
                };
                let made = self.call_function(n, "empty", callee, None, None, cx)?;
                cx.unify(made, Ty::with_args(ty, &args));
                return Some(made);
            }
        }
        let Some(mut callee) = found else {
            self.unknown_function(n, name, method, first.as_ref(), cx);
            return None;
        };
        let of = first.as_ref().map(|l| cx.resolve(l.ty));
        if let Some(of) = of.filter(|_| callee.full.contains('<')) {
            if !self.is_kind_known(&n.kids[0], of, name, cx) {
                return None;
            }
            if matches!(of, Ty::Unkinded(_)) {
                // Now that it has a kind, the function is the one for that.
                let known = self.resolve_callee(n, name, method, first.as_ref(), cx);
                callee = known.unwrap_or(callee);
            }
        }
        let stays = of == Some(LEN) && !self.sigs.runtime && stays_length(&callee.full);
        let made = self.call_function(n, name, callee, first, want, cx)?;
        // `v.len().saturating_add(limit)` is what the limit is.
        let is_beside = |k: &Node| k.ty.get().is_some_and(|t| cx.resolve(t) == U64);
        if !stays || n.kids[1..].iter().any(is_beside) {
            return Some(made);
        }
        let made = cx.resolve(made).map(&mut |t| (t == U64).then_some(LEN));
        cx.note(n, made);
        Some(made)
    }

    /// What a function `name` is called on. A number that was only used as a position so far is
    /// one for a function that goes by the kind of its number.
    fn as_position(&self, looked: Looked, name: &str, cx: &mut Cx<'_>) -> Looked {
        if !cx.is_position(looked.ty) || !leaves_range(name) && !self.sigs.has_own(LEN, name) {
            return looked;
        }
        Looked { ty: LEN, ..looked }
    }

    /// The function that does what Rust calls `name` for a value of this type, where that name
    /// means something else here.
    fn by_receiver<'n>(
        &mut self,
        n: &Node,
        name: &'n str,
        first: Option<&Looked>,
        cx: &mut Cx<'_>,
    ) -> Option<&'n str> {
        let of = first.map(|l| cx.resolve(l.ty));
        // The size of the least `i128` is a number only without a sign.
        if (name, of) == ("abs", Some(I128)) && n.val == ".unsigned_abs" {
            return Some("unsigned_abs");
        }
        if !n.val.starts_with('.') || n.kids.len() < 2 {
            return Some(name);
        }
        Some(match (name, of.map(Ty::target)) {
            ("replace", Some(Ty::Named("option", _))) => "put_in",
            ("take", Some(Ty::Named("set" | "BTreeSet", _))) => {
                match self.is_taken_out(n, first?, cx)? {
                    true => "take_out",
                    false => "take",
                }
            }
            // `m.iter().nth(1)` has nothing to do with the key 1.
            ("get", Some(Ty::Named("set" | "BTreeSet" | "map" | "BTreeMap", _)))
                if n.val == ".nth" =>
            {
                "nth"
            }
            _ => name,
        })
    }

    /// Whether `set.take(x)` takes the value `x` out of a set, and is not about the first `x`
    /// values of an iterator: that is written without its `iter()` here, as a set.
    fn is_taken_out(&mut self, n: &Node, set: &Looked, cx: &mut Cx<'_>) -> Option<bool> {
        // These give an iterator in Rust.
        const OF_TWO: [&str; 4] = [
            ".union",
            ".intersection",
            ".difference",
            ".symmetric_difference",
        ];
        let (of, x) = (&n.kids[0], &n.kids[1]);
        if n.val == TAKE_SOME || OF_TWO.contains(&&*of.val) {
            return Some(false);
        }
        let is_made = |s: &super::places::Spot| s.writable == super::places::Writable::Temporary;
        let is_place = set.spot.as_ref().is_some_and(|s| !is_made(s));
        // Only what can be changed loses a value.
        if x.kind != Kind::Ref && is_place && !set.is_writable() {
            return Some(false);
        }
        // `let mut it = if up { a.iter() } else { b.iter() };` can be changed as well.
        let var = cx.lookup(&of.val).filter(|_| of.kind == Kind::Var);
        let made = var.and_then(|v| cx.vars[v].decl?.kids.get(1));
        let is_set = |init: &Node| {
            init.kind == Kind::Call && init.val != "clone" && !OF_TWO.contains(&&*init.val)
        };
        if x.kind != Kind::Int && is_place && made.is_none_or(is_set) {
            return Some(true);
        }
        if let Some(is_lent) = Self::is_lent(x, cx) {
            return Some(is_lent);
        }
        let x = print_snippet(x);
        let msg = format!(
            "whether this takes the value `{x}` out of a set or the first `{x}` values of an iterator is not plain here; write `.take(&{x})` for the value, and `.skip(0).take({x})` for how many"
        );
        self.error(cx, "E0201", n, msg, None);
        None
    }

    /// Whether an argument that is a value of a set or a number is lent, as far as that can be
    /// seen.
    fn is_lent(x: &Node, cx: &Cx<'_>) -> Option<bool> {
        match x.kind {
            Kind::Ref | Kind::Str => Some(true),
            Kind::Int | Kind::Binary | Kind::Field | Kind::Index => Some(false),
            Kind::Var => {
                let (root, fields) = x.val.split_once('.').unwrap_or((&x.val, ""));
                let var = &cx.vars[cx.lookup(root)?];
                match var.ty.map(|t| cx.resolve(t)) {
                    _ if !fields.is_empty() => Some(false),
                    Some(Ty::Ref(..)) => Some(true),
                    // How many of them is a `usize`, which can be this one.
                    Some(Ty::I64 | crate::types::U64 | Ty::Infer(_)) | None => match var.decl {
                        Some(decl) => Self::is_lent(decl.kids.get(1)?, cx),
                        None => {
                            let params = cx.f.kids.first().filter(|p| p.kind == Kind::Params);
                            let is_param = params?.kids.iter().any(|p| p.val == root);
                            is_param.then_some(false)
                        }
                    },
                    _ => Some(true),
                }
            }
            _ => None,
        }
    }

    /// Looks at the value of an argument, under its `&` if there is one.
    pub(super) fn peel<'a>(
        &mut self,
        a: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Looked> {
        if a.kind == Kind::Call && a.val == crate::ast::AS_REF {
            return self.left_there(a, want, cx);
        }
        if a.kind != Kind::Ref {
            return self.look(a, want, cx);
        }
        if a.val == "&mut" && super::places::is_part(&a.kids[0]) {
            super::places::lend_part(&a.kids[0]);
        }
        let looked = self.child(a, 0, cx, |c, x, cx| c.look(x, want, cx))?;
        cx.note(a, looked.ty);
        // `m.entry(k).or_default()` adds the entry, even if it is only looked at then.
        if a.val == "&mut" && looked.is_writable() {
            self.freshen(&a.kids[0]);
        }
        Some(looked)
    }

    /// `place.as_ref()`: the value stays where it is, which shows if it has a function `drop`. A
    /// place in the `option` stands for it then. Anything else is the place itself.
    fn left_there<'a>(&mut self, n: &'a Node, want: Option<Ty>, cx: &mut Cx<'a>) -> Option<Looked> {
        let looked = self.child(n, 0, cx, |c, x, cx| c.look(x, want, cx))?;
        // What `impl AsRef<str> for Name` gives.
        let mut own = cx.resolve(looked.ty);
        while let Some((inner, _)) = own.behind() {
            own = cx.resolve(inner);
        }
        if self.sigs.has_own(own, "as_ref") && !self.sigs.runtime {
            let sigs: &'s Signatures = self.sigs;
            let looked = self.through(&n.kids[0], looked, cx);
            let full = sigs.own_name(own, "as_ref")?;
            let callee = Callee {
                sig: sigs.function(&full)?,
                full,
                fits: true,
                of: None,
            };
            let ty = self.call_function(n, "as_ref", callee, Some(looked), None, cx)?;
            cx.note(n, ty);
            return Some(Looked::made(ty));
        }
        let of = match cx.resolve(looked.ty) {
            Ty::Named("option", _) => Some("std::option::seen"),
            Ty::Named("result", _) => Some("std::result::seen"),
            _ => None,
        };
        let ends = self.sigs.shows_end(cx.resolve(looked.ty));
        let sigs: &'s Signatures = self.sigs;
        let Some((full, sig)) = of
            .filter(|_| ends)
            .and_then(|full| Some((full, sigs.function(full)?)))
        else {
            cx.note(n, looked.ty);
            cx.note_target(n, super::conversions::LOOKED_AT, &[]);
            return Some(looked);
        };
        let callee = Callee {
            full: full.to_string(),
            sig,
            fits: true,
            of: None,
        };
        let ty = self.call_function(n, "as_ref", callee, Some(looked), None, cx)?;
        cx.note(n, ty);
        Some(Looked::made(ty))
    }

    /// Whether the library has a function of this name for some kind of value.
    fn is_overloaded(&self, name: &str) -> bool {
        self.sigs.receivers(name).is_some()
    }

    fn resolve_callee(
        &self,
        n: &Node,
        name: &str,
        method: bool,
        first: Option<&Looked>,
        cx: &Cx<'_>,
    ) -> Option<Callee<'s>> {
        let sigs: &'s Signatures = self.sigs;
        if name.starts_with(RESERVED_PREFIX) && !sigs.runtime {
            return None;
        }
        let got = first.map(|l| cx.resolve(l.ty));
        let in_library = |m: &str| format!("{}::{m}::{name}", crate::defs::LIBRARY);
        // What gives its values one by one, and a list where only that will do.
        let is_chain = got.is_some_and(|t| self.is_chain(t));
        let is_endless = matches!(name, "cycle" | "scan" | "inspect" | "by_ref");
        let of_chains = got
            .filter(|t| is_chain || is_endless && (t.element().is_some() || t.items().is_some()));
        let of_chains = of_chains.map(|_| in_library("iter"));
        let of_library = got.and_then(|t| match t {
            Ty::Named(ty, _) if sigs.is_library_type(ty) => Some(ty),
            _ => None,
        });
        let receiver = match got {
            Some(LEN) if !leaves_range(name) => Some("i64"),
            _ => got.and_then(receiver_module).or(of_library),
        };
        let special = match is_chain {
            true => of_chains.clone(),
            false => receiver.map(in_library),
        };
        let wider = match is_chain {
            true => Some(in_library("vec")),
            false => got.and_then(wider_module).map(in_library),
        }; // `shape.area()` also finds the function beside the type of `shape`.
        let beside = got
            .filter(|_| method)
            .and_then(module_of_type)
            .map(|m| format!("{m}::{name}"));
        // The functions written into an `impl` of the type come before all others, but for those
        // that a number has by itself.
        let own = got.filter(|t| !self.is_by_itself(n, *t, cx));
        let own = own.and_then(|t| self.sigs.own_name(t, name));
        let of_handle = got.filter(|_| method).and_then(|t| self.of_handle(t, name));
        let own = of_handle.or(own);
        let by_trait = got.and_then(|t| Some((t, self.function_by_trait(t, name, cx)?)));
        let own = match &by_trait {
            Some((_, (full, _))) => Some(full.clone()),
            None => own,
        };
        let [inside, package, plain, library] = self.sigs.candidates(name, cx.module);
        // `shapes::Square::name` that stands in another module than the type.
        let elsewhere = match !method && !sigs.impls.is_empty() && name.contains("::") {
            true => sigs.find_function(name, cx.module).map(|(full, _)| full),
            false => None,
        };
        let plain = elsewhere.or(plain);
        // `std::max(a, b)` and `i64::max(a, b)` are never a function `max` of the program.
        let (written, _) = without_types(&n.val);
        // The library itself names its own modules that way, as `f64::name` in `f32`.
        let is_named = !sigs.runtime && names_library(written, name);
        let is_library = |full: &String| full.split("::").next() == Some(crate::defs::LIBRARY);
        let [inside, package, plain, beside] = [inside, package, plain, beside]
            .map(|full| full.filter(|f| !is_named || is_library(f)));
        // `text.trim()` is what the library has for a text, also in a program with a function
        // `trim`, and even inside of that one. The same for what it has for any value, as
        // `1.max(2)`.
        let names = match method && (receiver.is_some() || got.and_then(receiver_module).is_some())
        {
            true => [
                own, special, wider, library, inside, package, plain, beside, of_chains,
            ],
            false => [
                own, inside, package, plain, beside, special, wider, library, of_chains,
            ],
        };
        let known: Vec<Callee<'s>> = names
            .into_iter()
            .flatten()
            .filter_map(|full| {
                let sig = sigs.function(&full)?;
                // `drop(x)` lets a value go; what happens then is not called by itself.
                if sigs.is_private(&full, cx.module) || sigs.is_destructor(&full) {
                    return None;
                }
                let of = match &by_trait {
                    Some((ty, (known, of))) if *known == full => Some((*ty, *of)),
                    _ => None,
                };
                Some(Callee {
                    full,
                    sig,
                    fits: false,
                    of,
                })
            })
            .collect();
        let fits = |c: &Callee<'_>| match (c.sig.params.first(), got) {
            (Some(p), Some(g)) => {
                let goes_through = match p {
                    Ty::Named("iter", _) => self.values_of(g).is_some(),
                    Ty::Slice(_, false) => is_chain && c.full.starts_with("std::vec::"),
                    // `round(1.5)` in a program with `fn round(x: f32)` is that function, and
                    // the literal is an `f32`.
                    _ if !method && !is_library(&c.full) => {
                        short_floats::others_of(g).any(|g| could_take(*p, g))
                    }
                    _ => false,
                };
                c.sig.params.len() == n.kids.len() && (could_take(*p, g) || goes_through)
            }
            // `reader.read_line(&mut text)` is not the function `read_line()`.
            (None, Some(_)) => !method,
            _ => true,
        };
        // One for lists serves other collections only where nothing else does.
        let is_wide = |c: &Callee<'_>| {
            let first = c.sig.params.first();
            matches!(first, Some(Ty::Slice(..))) && got.is_some_and(|g| g.items().is_some())
        };
        let exact = known.iter().position(|c| fits(c) && !is_wide(c));
        // `first(1..5)` is the `first` of the program, which takes a list, in any case.
        let is_own = |c: &Callee<'_>| {
            let first = c.sig.params.first().zip(got);
            let takes = first.is_some_and(|(p, g)| takes_list_of(*p, g));
            let takes = takes && c.sig.params.len() == n.kids.len();
            !method && !sigs.runtime && !is_library(&c.full) && (takes || fits(c))
        };
        let own = known.iter().position(is_own);
        let exact = own.or(exact);
        let best = exact.or_else(|| known.iter().position(fits));
        if let (None, Some(got)) = (best.filter(|_| got.is_some()), got.filter(|_| method)) {
            // What anything has that can be read or written to.
            let modules = sigs.stream_modules(got.target(), &cx.bounds);
            let mut all = modules.into_iter().flatten().map(in_library);
            if let Some((full, sig)) = all.find_map(|f| sigs.function(&f).map(|s| (f, s))) {
                return Some(Callee {
                    full,
                    sig,
                    fits: true,
                    of: None,
                });
            }
        }
        let found = known.into_iter().nth(best.unwrap_or(0))?;
        Some(Callee {
            fits: best.is_some(),
            ..found
        })
    }

    fn unknown_function<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        method: bool,
        first: Option<&Looked>,
        cx: &mut Cx<'a>,
    ) {
        // The arguments may hold mistakes of their own.
        let from = usize::from(first.is_some());
        for i in from..n.kids.len() {
            self.child(n, i, cx, |c, a, cx| c.peel(a, None, cx));
        }
        if first.is_some_and(|l| self.lacks_itself(n, l, cx)) {
            return;
        }
        if let Some(l) = first {
            let ty = cx.resolve(l.ty).target();
            let all = self.sigs.traits_with(ty, name);
            if let [one, ..] = all.as_slice() {
                let msg = format!(
                    "a `{}` has a function `{name}` for each of the traits `{}`; say which one is meant, as in `{one}::{name}(..)`",
                    ty.name(),
                    all.join("`, `")
                );
                self.error(cx, "E0102", n, msg, None);
                return;
            }
        }
        // One type of the library has an `eq` that can be called, but no list has.
        let is_list = |ty: Ty| self.is_chain(ty) || ty.element().is_some();
        // `key.borrow()` for a `K: Borrow<Q>` is the key itself; a `RefCell` has another one.
        let is_itself = name == "borrow" && n.kids.len() == 1;
        let is_unknown = is_itself && first.is_some()
            || name == "eq" && first.is_some_and(|l| is_list(cx.resolve(l.ty)));
        let kinds = self.sigs.receivers(name).filter(|_| !is_unknown);
        if let (Some(l), Some(kinds)) = (first, kinds) {
            let ty = cx.resolve(l.ty);
            if name == "as_mut" && n.kids.len() == 1 && !matches!(ty, Ty::Infer(_)) {
                // What is in a `Box` stands for itself.
                let fix = self.swap(cx, n, &foreign::lent(&n.kids[0]), "lend it".to_string());
                let msg = format!(
                    "`as_mut` looks into an `option`; a `{}` is lent with `&mut`",
                    ty.name()
                );
                self.error(cx, "E0403", n, msg, Some(fix));
                return;
            }
            if kinds.as_slice() == ["AskedFormat"] {
                let msg = format!(
                    "what a placeholder such as `{{:>8}}` says is known in the function `fmt` alone; ask for it there and hand the answer on, as in `let asked = f.{name}();`"
                );
                self.error(cx, "E0102", n, msg, None);
                return;
            }
            let is_for_lists = kinds.contains(&"vec");
            let kinds = kinds.join("`, `");
            let msg = format!(
                "there is no `{name}` for `{}`, only for `{kinds}`",
                ty.name()
            );
            // `table.into_iter().map(..)` for a type that says how to go through it.
            let through = match ty.target() {
                Ty::Named(own, _) if is_for_lists => Some(format!("{own}::into_iter")),
                _ => None,
            };
            let through = through.filter(|f| self.sigs.function(f).is_some());
            let fix = through.map(|function| {
                let lent = Node::new(Kind::Ref, "&", vec![n.kids[0].clone()]);
                let mut better = n.clone();
                better.kids[0] = Node::new(Kind::Call, function, vec![lent]);
                self.swap(cx, n, &better, "go through what is in it".to_string())
            });
            // Rust says it with a trait, so nothing is missing in the program.
            let code = if fix.is_some() { "E0201" } else { "E0102" };
            self.error(cx, code, n, msg, fix);
            return;
        }
        if n.kids.is_empty() && self.sigs.receivers(name).is_some() {
            let msg = format!("`{name}` works on a value: `x.{name}()`");
            self.error(cx, "E0202", n, msg, None);
            return;
        }
        let written = |new: &str| {
            if method {
                format!(".{new}")
            } else {
                new.to_string()
            }
        };
        if let Some((new, why)) = foreign::call(n, name) {
            let fix = self.swap(cx, n, &new, why.to_string());
            let fix = if foreign::is_of_rust(name) && why != foreign::ITSELF {
                fix.guess()
            } else {
                fix
            };
            let msg = format!("unknown function `{name}`; {why}");
            self.error(cx, "E0102", n, msg, Some(fix));
            return;
        }
        if let Some(why) = foreign::after_panic(name) {
            let msg = format!("there is no `{name}`: {why}");
            self.error(cx, "E0102", n, msg, None);
            return;
        }
        if let Some(why) = foreign::without(name).filter(|_| method) {
            self.error(cx, "E0102", n, format!("there is no `{name}`; {why}"), None);
            return;
        }
        let vars: Vec<&str> = cx.names().filter(|v| cx.callable(v).is_some()).collect();
        // For a method, those beside the type of the value come first.
        let beside = first.map(|l| cx.resolve(l.ty)).and_then(module_of_type);
        let near = beside.and_then(|m| {
            let names = self.sigs.function_names(m);
            suggest(name, names.into_iter().filter(|n| !n.contains("::")))
        });
        let handle = first.and_then(|l| cx.resolve(l.ty).handle());
        let known = match (&near, handle) {
            (Some(best), _) => vec![best.name.as_str()],
            (None, Some(kind)) => self.sigs.functions_for(kind),
            (None, None) => self.sigs.function_names(cx.module),
        };
        let variants = self.sigs.variant_names(cx.module);
        let variants = variants.iter().map(String::as_str);
        let names = known.into_iter().chain(vars).chain(variants);
        let fix = self.did_you_mean(cx, n, name, names, written);
        let owner = name.split_once("::").map(|(owner, _)| owner);
        let private = self.sigs.is_private(name, cx.module) && self.sigs.function(name).is_some();
        let hint = match owner {
            _ if private => "; a name that starts with `_` is for its package alone".to_string(),
            Some(t) if self.sigs.find_type(t, cx.module).is_some() => {
                "; a type has no functions of its own, functions stand by themselves".to_string()
            }
            _ if method => "; `a.f(b)` calls the function `f(a, b)`".to_string(),
            _ if fix.is_none() => self.no_module(name),
            _ => String::new(),
        };
        let msg = format!("unknown function `{name}`{hint}");
        self.error(cx, "E0102", n, msg, fix);
    }

    /// Reports a wrong number of arguments.
    fn count<'a>(&mut self, n: &'a Node, name: &str, takes: usize, cx: &mut Cx<'a>) -> Option<()> {
        if n.kids.len() == takes {
            return Some(());
        }
        let msg = format!("`{name}` takes {takes} argument(s), found {}", n.kids.len());
        self.error(cx, "E0202", n, msg, None);
        None
    }

    pub(super) fn call_function<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        callee: Callee<'s>,
        first: Option<Looked>,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let sig = callee.sig;
        self.count(n, name, sig.params.len(), cx)?;
        if callee.full.split("::").next() != Some(crate::defs::LIBRARY) {
            for (a, param) in n.kids.iter().zip(&sig.params) {
                self.has_room_in(a, *param, cx);
            }
        }
        let mut first = first;
        if let Some(found) = self.tried_for_each(n, &callee.full, &mut first, want, cx) {
            return found;
        }
        if callee.full.ends_with("::flat_map") && self.ends_in_option(&n.kids[1], cx) {
            // Of what is there or not, `filter_map` takes what is there.
            let mut better = n.clone();
            better.val = better.val.replace("flat_map", "filter_map");
            let how = "take what is there with `filter_map`".to_string();
            let fix = self.swap(cx, n, &better, how);
            let msg =
                "`flat_map` takes a function that gives a list, and this one gives an `option`";
            self.error(cx, "E0201", n, msg.to_string(), Some(fix));
            return None;
        }
        if callee.full == "std::string::push" {
            // A number is a byte, and a character is all bytes it takes. What `into` makes here
            // is a character in Rust, of a byte as well.
            let added = self.child(n, 1, cx, |c, a, cx| c.peel(a, None, cx))?;
            let is_made = n.kids[1].kind == Kind::Call && n.kids[1].val == ".into";
            let is_char = is_made || cx.resolve(added.ty) == Ty::Char;
            let full = "std::string::push_char";
            if let Some(sig) = self.sigs.function(full).filter(|_| is_char) {
                cx.note_target(n, full, &[]);
                self.arguments(n, &[sig.params[0], Ty::Char], first, &[], cx);
                return Some(sig.ret);
            }
        }
        let of_any = match callee.full.as_str() {
            "std::is_of" => Some("is"),
            "std::downcast_ref" => Some("downcast_ref"),
            "std::downcast" => Some("downcast"),
            _ => None,
        };
        if let Some(asks) = of_any {
            // What an error was made of is kept in a way of its own.
            let ty = match &first {
                Some(looked) => looked.ty,
                None => self.child(n, 0, cx, |c, a, cx| c.peel(a, None, cx))?.ty,
            };
            let full = format!("std::error::{asks}");
            let sigs: &'s Signatures = self.sigs;
            let of_error = sigs.function(&full);
            if let (crate::types::ERROR, Some(sig)) = (cx.resolve(ty).target(), of_error) {
                let callee = Callee {
                    full,
                    sig,
                    fits: true,
                    of: None,
                };
                return self.call_function(n, name, callee, first, want, cx);
            }
        }
        if let Some(at) = pattern_at(&callee.full).filter(|at| *at < n.kids.len()) {
            // What to look for in a text: another one, a character, one of several, or one
            // for which a function says so.
            let what = match &n.kids[at] {
                r if r.kind == Kind::Ref => &r.kids[0],
                a => a,
            };
            let kind = match what.kind {
                Kind::Lambda => Some("where"),
                Kind::Str | Kind::Char => None,
                // Whatever gives the value: its type says which of the three it is.
                _ => {
                    let looked = self.child(n, at, cx, |c, a, cx| c.peel(a, None, cx))?;
                    match cx.resolve(looked.ty).target() {
                        Ty::Fn(..) => Some("where"),
                        ty if ty.element().is_some() => Some("any"),
                        _ => None,
                    }
                }
            };
            let sigs: &'s Signatures = self.sigs;
            let other = kind.map(|kind| format!("{}_{kind}", callee.full));
            if let Some((full, sig)) = other.and_then(|f| sigs.function(&f).map(|s| (f, s))) {
                let callee = Callee {
                    full,
                    sig,
                    fits: true,
                    of: None,
                };
                return self.call_function(n, name, callee, first, want, cx);
            }
        }
        let beside = self.chain_beside(n, &callee.full, cx);
        let sigs: &'s Signatures = self.sigs;
        if let Some((full, sig)) = beside.and_then(|f| sigs.function(&f).map(|s| (f, s))) {
            let callee = Callee {
                full,
                sig,
                fits: true,
                of: None,
            };
            return self.call_function(n, name, callee, first, want, cx);
        }
        // `a.append(b)` for a `b` that is a `&mut` empties it.
        if let (Some(of), [_, more]) = (callee.full.strip_suffix("::append"), n.kids.as_slice()) {
            let sigs: &'s Signatures = self.sigs;
            let full = format!("{of}::append_from");
            let empties = of.starts_with("std::") && Self::is_lent_to_change(more, cx);
            if let Some(sig) = sigs.function(&full).filter(|_| empties) {
                let callee = Callee {
                    full,
                    sig,
                    fits: true,
                    of: None,
                };
                return self.call_function(n, name, callee, first, want, cx);
            }
        }
        if let Some(full) = self.only_seen(n, &callee.full, first.as_ref(), cx) {
            let sigs: &'s Signatures = self.sigs;
            let callee = Callee {
                sig: sigs.function(&full)?,
                full,
                fits: true,
                of: None,
            };
            return self.call_function(n, name, callee, first, want, cx);
        }
        if self.hands_over_list(n, &callee.full, cx) {
            let sigs: &'s Signatures = self.sigs;
            let full = "std::vec::append_own".to_string();
            let callee = Callee {
                sig: sigs.function(&full)?,
                full,
                fits: true,
                of: None,
            };
            return self.call_function(n, name, callee, first, want, cx);
        }
        if matches!(
            callee.full.as_str(),
            "std::vec::flatten" | "std::vec::concat"
        ) {
            // What is there among options and results is as good as lists of one element.
            let elem = first.as_ref().and_then(|l| cx.resolve(l.ty).element());
            let other = match elem.map(|e| cx.resolve(e)) {
                Some(Ty::String | Ty::Char) if name == "concat" => Some("std::vec::concat_text"),
                _ if name == "concat" => None,
                Some(Ty::Named("option", _)) => Some("std::vec::flatten_some"),
                Some(Ty::Named("result", _)) => Some("std::vec::flatten_ok"),
                _ => None,
            };
            let sigs: &'s Signatures = self.sigs;
            if let Some((full, sig)) = other.and_then(|f| Some((f, sigs.function(f)?))) {
                let callee = Callee {
                    full: full.to_string(),
                    sig,
                    fits: true,
                    of: None,
                };
                return self.call_function(n, name, callee, first, want, cx);
            }
        }
        if callee.full == "std::vec::join" && n.kids.len() == 2 {
            // `lists.join(&0)` has an element between two of them, and `lists.join(&[0, 0][..])` a list.
            let elem = first.as_ref().and_then(|l| cx.resolve(l.ty).element());
            if let Some(Ty::Vec(_)) = elem.map(|e| cx.resolve(e)) {
                let between = self.child(n, 1, cx, |c, a, cx| c.peel(a, None, cx))?;
                let full = match cx.resolve(between.ty).element() {
                    Some(_) => "std::vec::join_lists",
                    None => "std::vec::join_with",
                };
                let sigs: &'s Signatures = self.sigs;
                let callee = Callee {
                    full: full.to_string(),
                    sig: sigs.function(full)?,
                    fits: true,
                    of: None,
                };
                return self.call_function(n, name, callee, first, want, cx);
            }
        }
        if matches!(callee.full.as_str(), "std::vec::first" | "std::vec::take") {
            if let Some(better) = super::iterators::only_some_lines(n) {
                let how = "read only the lines that are wanted".to_string();
                let fix = self.swap(cx, n, &better, how);
                let msg = "`lines` reads all lines of the input at once, and nothing is left for what reads after this; `lines_up_to(n)` reads the first ones".to_string();
                self.error(cx, "E0604", n, msg, Some(fix));
                return None;
            }
        }
        if callee.full == "std::option::flatten" {
            // `for x in lists.get(key).into_iter().flatten()`: what is in the list, if there is one.
            let inside = first.as_ref().map(|l| cx.resolve(l.ty).target());
            let list = match inside {
                Some(Ty::Named("option", [inside])) => Some(cx.resolve(*inside).target()),
                _ => None,
            };
            let is_list = list.is_some_and(|t| t.element().is_some() || t.items().is_some());
            let sigs: &'s Signatures = self.sigs;
            let other = "std::option::unwrap_or_default";
            if let Some(sig) = sigs.function(other).filter(|_| is_list) {
                let callee = Callee {
                    full: other.to_string(),
                    sig,
                    fits: true,
                    of: None,
                };
                return self.call_function(n, name, callee, first, want, cx);
            }
        }
        let is_wide = |types: &Vec<Ty>| types.iter().any(|t| t.is_wide());
        if cx.type_args.as_ref().is_some_and(is_wide) {
            // `(1..=30).product::<u128>()`: a range has the usual numbers only.
            let of_list = match callee.full.as_str() {
                "std::range::sum" => Some("std::vec::sum"),
                "std::range::product" => Some("std::vec::product"),
                _ => None,
            };
            let sigs: &'s Signatures = self.sigs;
            if let Some((full, sig)) = of_list.and_then(|f| Some((f, sigs.function(f)?))) {
                let callee = Callee {
                    full: full.to_string(),
                    sig,
                    fits: true,
                    of: None,
                };
                return self.call_function(n, name, callee, first, want, cx);
            }
        }
        if matches!(callee.full.as_str(), "std::vec::sum" | "std::vec::product") {
            // Up to the first that is missing or went wrong.
            let elem = first.as_ref().map(|l| cx.resolve(l.ty));
            let elem = elem.and_then(|ty| self.values_of(ty));
            let kind = match elem.map(|e| cx.resolve(e)) {
                Some(Ty::Named("option", _)) => Some("some"),
                Some(Ty::Named("result", _)) => Some("ok"),
                _ => None,
            };
            let sigs: &'s Signatures = self.sigs;
            let other = kind.map(|kind| format!("{}_{kind}", callee.full));
            if let Some((full, sig)) = other.and_then(|f| sigs.function(&f).map(|s| (f, s))) {
                let callee = Callee {
                    full,
                    sig,
                    fits: true,
                    of: None,
                };
                return self.call_function(n, name, callee, first, want, cx);
            }
        }
        if Self::is_of_chains(&callee.full) {
            cx.called = Some(callee.full.clone());
        }
        cx.is_of_library = callee.full.split("::").next() == Some(crate::defs::LIBRARY);
        cx.calls_for_each |= super::turns::is_step(&callee.full);
        let changes = matches!(sig.params.first(), Some(Ty::Ref(_, true)));
        if callee.full.starts_with("std::string::") && !changes {
            self.no_value_to_find(n, cx);
        }
        for effect in &sig.effects {
            self.need_effect(cx, n, name, effect);
        }
        self.note_unseen(&callee.full, &sig.params, cx);
        if sig.is_static {
            let msg = format!("`{name}` is a value and no function; leave out the `()`");
            self.error(cx, "E0102", n, msg, None);
            return None;
        }
        if sig.generics.is_empty() {
            cx.note_target(n, &callee.full, &[]);
            let kept = self.kept_lambdas(n, &sig.params, sig.ret, cx);
            self.arguments(n, &sig.params, first, &kept, cx);
            Self::note_chain(n, sig.ret, cx);
            Self::note_lent(sig.ret, cx);
            let ret = cx.given_by_library(n, sig.ret);
            return Some(Self::given_back(ret, sig.never, cx));
        }
        let args: Vec<Ty> = sig.generics.iter().map(|_| cx.fresh()).collect();
        let mut written = std::mem::take(&mut cx.type_args).unwrap_or_default();
        if let (Some(Ty::Named(_, of_type)), true) = (
            sig.params.first().map(|p| p.target()),
            n.val.starts_with('.') && !written.is_empty(),
        ) {
            // `scanner.token::<i64>()` says nothing about the type of `scanner`.
            let open = of_type.iter().map(|_| cx.fresh());
            written = open.chain(written).collect();
        }
        if !self.take_types(n, name, &written, &args, cx) {
            return None;
        }
        let params: Vec<Ty> = sig
            .params
            .iter()
            .map(|p| p.subst(&sig.generics, &args))
            .collect();
        let ret = sig.ret.subst(&sig.generics, &args);
        if cx.has_kinds
            && self.sigs.makes_any(crate::defs::last_part(&callee.full))
            && !cx.is_of_library
        {
            cx.made
                .extend(args.iter().map(|t| (*t, callee.full.clone())));
        }
        if !self.of_trait(n, name, &callee.full, callee.of, &args, cx) {
            return None;
        }
        let slots = sig.params.iter().enumerate().filter(|(i, p)| {
            let is_self = *i == 0 && callee.of.is_some();
            !is_self && matches!(p, Ty::Ref(Ty::Param(_), true)) && !only_streams(sig, **p)
        });
        cx.open_slots = slots.map(|(i, _)| i).collect();
        for (i, of) in &sig.bounds {
            if matches!(*of, READ | BUF_READ) {
                let param = Ty::Param(sig.generics[*i]);
                let read = sig.params.iter().zip(&n.kids);
                let read = read.filter(|(p, _)| p.target() == param);
                cx.read_from
                    .extend(read.map(|(_, a)| std::ptr::from_ref(a)));
            }
        }
        for (i, of) in &sig.bounds {
            let of = of.subst(&sig.generics, &args);
            self.promise(args[*i], of, n, cx);
            // `fn all<R: Rule>(rule: R)` can be handed a lambda, if functions have the trait.
            let param = Ty::Param(sig.generics[*i]);
            let mut given = sig.params.iter().zip(&n.kids);
            if given.any(|(p, a)| p.target() == param && a.kind == Kind::Lambda) {
                if let Some(function) = self.as_function(of, cx) {
                    cx.unify(args[*i], function);
                }
            }
        }
        // `"7".parse().unwrap_or(18446744073709551615)` for an `i128`
        let wide = want.filter(|t| t.is_wide() && n.kids.iter().any(super::wide::is_large));
        if let (Ty::Infer(_), Some(wide)) = (ret, wide) {
            cx.unify(ret, wide);
        }
        self.adopt(ret, want, cx);
        if let Some(kind) = want.map(|t| cx.resolve(t)).filter(|t| t.is_whole()) {
            // `let sum: u8 = v.iter().fold(0, |a, b| ..);`, whose lambda goes by the kind of `a`.
            let starts = |(a, p): (&Node, &Ty)| *p == ret && super::exprs::is_int_literal(a);
            if matches!(ret, Ty::Infer(_)) && n.kids.iter().zip(&params).any(starts) {
                cx.unify(ret, kind);
            }
        }
        cx.note_target(n, &callee.full, &args);
        let kept = match self.as_objects(sig, callee.of, n, cx) {
            Some((params, ret)) => self.kept_lambdas(n, &params, ret, cx),
            None => self.kept_lambdas(n, &sig.params, sig.ret, cx),
        };
        cx.in_scope = callee.full == "std::scope::spawn";
        self.arguments(n, &params, first, &kept, cx);
        if matches!(
            &*callee.full,
            "std::exchange" | "std::replace" | "std::take"
        ) {
            self.not_the_reference(n, cx);
        }
        Self::note_chain(n, ret, cx);
        if !Self::is_of_chains(&callee.full) {
            for a in &args {
                if self.only_here(n, *a, true, cx) {
                    return None;
                }
            }
        }
        if std::mem::take(&mut cx.in_scope) || callee.full == "std::scope::spawn" {
            Self::thread_started(n, cx);
        }
        if callee.full == "std::vec::par_map" {
            self.runs_side_by_side(&n.kids[1], cx);
        }
        Self::note_lent(ret, cx);
        self.fitting(n, &callee.full, &args, cx);
        if matches!(callee.full.as_str(), "std::vec::sum" | "std::vec::product") {
            let ty = cx.resolve(args[0]);
            let is_any = self.sigs.runtime && matches!(ty, Ty::Param(_));
            let is_any = is_any || Self::is_numeric(ty, cx);
            if !ty.is_whole() && !ty.has_point() && !ty.is_wide() && ty != BIG && !is_any {
                let msg = format!("`{name}` takes a list of numbers, found `{}`", ty.name());
                self.error(cx, "E0201", n, msg, None);
                return None;
            }
        }
        for a in &args {
            if let ty @ (Ty::Arr(..) | Ty::Slice(..) | Ty::Ref(..)) = cx.resolve(*a) {
                // `list.iter().find_map(|x| x.downcast_ref::<T>())`: the place of what was found
                // is in the list, unless that was made for the call.
                let of = if n.kids[0].kind == Kind::Ref {
                    &n.kids[0].kids[0]
                } else {
                    &n.kids[0]
                };
                let stays = matches!(of.kind, Kind::Var | Kind::Field | Kind::Index);
                let is_found =
                    callee.full == "std::vec::find_map" && matches!(ty, Ty::Ref(_, true));
                if self.takes_places(&callee.full, ty) || is_found && stays {
                    continue;
                }
                let msg = format!(
                    "`{name}` works on any type of value, but not on the borrowed list `{}`; `clone` makes a `vec` of it",
                    ty.name()
                );
                let fix = self.with_copies(n, cx);
                self.error(cx, "E0401", n, msg, fix);
            }
        }
        let ret = self.sigs.filled(cx.resolve(ret), &[], &[]);
        Some(Self::given_back(ret, sig.never, cx))
    }

    /// The call with a function that gives copies, where it gives places: a list cannot hold
    /// `x.downcast_ref::<T>()` of each of its elements.
    fn with_copies(&self, n: &Node, cx: &Cx<'_>) -> Option<crate::diag::Fix> {
        let at = n.kids.iter().position(|k| k.kind == Kind::Lambda)?;
        let mut better = n.clone();
        let body = better.kids[at].kids.last_mut()?;
        let last = body.kids.last_mut()?;
        let value = match last.kind {
            Kind::Return | Kind::ExprStmt => last.kids.first_mut()?,
            _ => last,
        };
        let copy = match cx.resolve(value.ty.get()?) {
            Ty::Ref(_, true) => Node::new(Kind::Call, "clone", vec![value.clone()]),
            got => Self::owned(value, got)?.0,
        };
        *value = copy;
        let how = "take copies of what is lent".to_string();
        Some(self.swap(cx, n, &better, how))
    }

    /// Whether a lambda ends with a call of a function of the program that gives an `option`.
    fn ends_in_option(&self, lambda: &Node, cx: &Cx<'_>) -> bool {
        let mut last = lambda;
        while matches!(last.kind, Kind::Lambda | Kind::Block) {
            match last.kids.last() {
                Some(value) => last = value,
                None => return false,
            }
        }
        if last.kind != Kind::Call {
            return false;
        }
        if let Some(name) = last.val.strip_prefix('.') {
            const OPTIONS: [&str; 8] = [
                "get",
                "first",
                "last",
                "find",
                "find_map",
                "position",
                "split_once",
                "pop",
            ];
            // `map.get(key)` for a `map` from around the lambda, or no type has such a function.
            let of = last.kids.first().filter(|x| x.kind == Kind::Var);
            let of = of.and_then(|x| cx.vars[cx.lookup(&x.val)?].ty);
            let of_library = of.is_some_and(|t| receiver_module(cx.resolve(t).target()).is_some());
            let is_only = of_library || self.sigs.with_name(name).is_empty();
            return OPTIONS.contains(&name) && is_only;
        }
        let function = self.sigs.find_function(&last.val, cx.module);
        function.is_some_and(|(_, f)| matches!(f.ret, Ty::Named("option", _)))
    }

    /// The type of a call. One that does not come back fits everywhere.
    fn given_back(ret: Ty, never: bool, cx: &mut Cx<'_>) -> Ty {
        if !never {
            return ret;
        }
        cx.stop();
        cx.fresh_never()
    }

    /// Whether a function of the library compares the values it is used with.
    fn compares(full: &str) -> bool {
        let Some((module, name)) = full.rsplit_once("::") else {
            return false;
        };
        let known = [
            "sort",
            "sorted",
            "is_sorted",
            "contains",
            "index_of",
            "unique",
            "dedup",
            "counts",
            "max",
            "min",
            "clamp",
            "cmp",
            "hash",
            "greatest",
            "least",
            "lower_bound",
            "upper_bound",
            "binary_search",
            "starts_with",
            "ends_with",
            "to_set",
            "to_btree_set",
            "to_heap",
            "to_binary_heap",
        ];
        matches!(module, "std" | "std::vec") && known.contains(&name)
    }

    /// What some functions of the library ask of the types they are used with. One that is
    /// not known yet is looked at when the function around the call has been read.
    fn fitting(&mut self, n: &Node, full: &str, args: &[Ty], cx: &mut Cx<'_>) {
        let read = match (full, args) {
            ("std::string::parse", [t, e]) => Some((*t, *e, "from_str")),
            ("std::try_into", [from, t, e]) => {
                Some((*t, *e, crate::projected::tried_from(cx.resolve(*from))))
            }
            _ => None,
        };
        if let Some((ty, ..)) = read {
            cx.read.push(ty);
            cx.readings.extend(read);
            self.settle_readings(cx);
        }
        if let ("std::try_into", [from, t, _], false) = (full, args, self.sigs.apart.is_empty()) {
            let (from, to) = (cx.resolve(*from), cx.resolve(*t));
            if self.tried_apart(n, to, from, cx) {
                return;
            }
            if matches!(to, Ty::Infer(_)) {
                let what = "a `_` is made of several types; say of which one here, as in `Name::try_from(x)`";
                let doubt = super::make_diag(
                    self.project,
                    "E0201",
                    what.to_string(),
                    n.span,
                    cx.path_str(),
                    None,
                );
                let is_one = |sigs: &Signatures, t: Ty| !matches!(t, Ty::Named(name, _) if sigs.apart.contains_key(&format!("{name}::try_from")));
                cx.demands.push((*t, is_one, doubt));
            }
        }
        let (ty, fits, what): (Ty, fn(&Signatures, Ty) -> bool, &str) = match (full, args) {
            ("std::string::parse", [t, _]) => (
                *t,
                |sigs, t| match t {
                    t if t.is_wide() => true,
                    Ty::Named(name, _) => sigs.function(&format!("{name}::from_str")).is_some(),
                    // Whoever calls the function says what it is.
                    Ty::Param(_) => true,
                    t => t.is_scalar() || t == Ty::String,
                },
                "`parse` reads a number, a `bool` or a type with a function `from_str`, not a `_`",
            ),
            ("std::try_into", [_, t, _]) => (
                *t,
                |sigs, t| match t {
                    t if t.is_wide() => true,
                    Ty::Named(name, _) => sigs.function(&format!("{name}::try_from")).is_some(),
                    t => t.is_whole() || t == Ty::Char,
                },
                "`try_into` makes a whole number, a character or a type with a function `try_from`, not a `_`",
            ),
            ("std::vec::sort_by" | "std::vec::min_by" | "std::vec::max_by", [_, r]) => (
                *r,
                |_, t| matches!(t, Ty::Bool | ORDERING),
                "the function says whether the first one comes before the second, `a < b` or `a.cmp(b)`, and does not give a `_`",
            ),
            (
                "std::take"
                | "std::empty"
                | "std::option::unwrap_or_default"
                | "std::result::unwrap_or_default",
                [t, ..],
            ) => (
                *t,
                Signatures::has_start,
                "there is no empty value of type `_`; say with `replace` or `unwrap_or` what to put there",
            ),
            (_, [t, ..]) if !self.sigs.traits.is_empty() && Self::compares(full) => (
                *t,
                |sigs, t| sigs.has_object(t).is_none_or(|of| sigs.has_own(of, "cmp")),
                "values of type `_` cannot be compared, since the types of two can differ; go by what a function of the trait gives, as in `sort_by_key(|x| x.name())`",
            ),
            _ => return,
        };
        let doubt = super::make_diag(
            self.project,
            "E0201",
            what.to_string(),
            n.span,
            cx.path_str(),
            None,
        );
        cx.demands.push((ty, fits, doubt));
    }

    /// Whether the program has a function of this name.
    fn is_declared(&self, name: &str, module: &str) -> bool {
        let of_library = |full: &str| full.split("::").next() == Some(crate::defs::LIBRARY);
        self.sigs
            .find_function(name, module)
            .is_some_and(|(full, _)| !of_library(&full))
    }

    /// `text.replace("{name}", x)` most likely looks for the text itself, not for the value
    /// of `name`, which could be handed over without a string around it.
    fn no_value_to_find(&mut self, n: &Node, cx: &mut Cx<'_>) {
        for (i, a) in n.kids.iter().enumerate().skip(1) {
            let [template, value] = a.kids.as_slice() else {
                continue;
            };
            if a.kind == Kind::Call && a.val == "format" && template.val == "{}" {
                let value = print_snippet(value);
                let text = Node::new(Kind::Str, format!("{{{value}}}"), vec![]);
                cx.path.push((Kind::Call, i));
                let how = "take the braces as they are".to_string();
                let fix = self.swap(cx, a, &text, how).guess();
                let msg = format!(
                    "`{{{value}}}` stands for the value of `{value}`; to look for that, write `{value}` or `to_string({value})`, and to look for the text itself `\\{{{value}}}`"
                );
                self.error(cx, "E0212", a, msg, Some(fix));
                cx.path.pop();
            }
        }
    }

    /// Checks the arguments of a call against the parameter types. `first` is what
    /// looking at the first one found, if that was done already. `kept` are the lambdas
    /// among them that the function could keep.
    pub(super) fn arguments<'a>(
        &mut self,
        n: &'a Node,
        params: &[Ty],
        first: Option<Looked>,
        kept: &[usize],
        cx: &mut Cx<'a>,
    ) {
        let start = cx.mark();
        // Whether what the values come from goes on after the call.
        let called = cx.called.take();
        let is_of_library = std::mem::take(&mut cx.is_of_library);
        let function = called
            .as_deref()
            .and_then(|f| f.strip_prefix("std::iter::"));
        let keeps = function.is_some_and(super::iterators::goes_on_after);
        let mut lent: Vec<Lent> = Vec::new();
        // Where the part of the log about each argument starts.
        let mut marks: Vec<usize> = Vec::with_capacity(params.len() + 1);
        let mut first = first;
        let open_slots = std::mem::take(&mut cx.open_slots);
        for (i, param) in params.iter().enumerate() {
            // `store.put(key, value)` for a `S::Key`, now that `S` is known.
            let known =
                has_following(*param).then(|| self.sigs.filled(cx.resolve(*param), &[], &[]));
            let param = known.as_ref().unwrap_or(param);
            marks.push(if i == 0 { start } else { cx.mark() });
            let known = if i == 0 { first.take() } else { None };
            // The left side of `a[i]` and `a += b` is lent as the one before a dot is.
            let is_operator = matches!(n.kind, Kind::Index | Kind::Binary | Kind::AssignIndex);
            let receiver = i == 0 && (n.val.starts_with('.') || is_operator);
            let asked = match is_of_library {
                true if !receiver || *param == RANGE => cx.asked_by_library(n, i, *param),
                true => *param,
                false => match self.asked_to_convert(n, i, *param, cx) {
                    Some(asked) => asked,
                    None => continue,
                },
            };
            let param = &asked;
            let is_lambda = n.kids[i].kind == Kind::Lambda;
            cx.lends = cx.is_lambda(&n.kids[i]) && !kept.contains(&i);
            self.no_second_state(n, &n.kids[i], cx);
            Self::note_named(&n.kids[i], cx);
            let (outer, mark) = (cx.vars.len(), cx.mark());
            if let Ty::Named("iter", [elem]) = *param {
                let used = self.child(n, i, cx, |c, a, cx| {
                    c.gone_through(a, *elem, known, keeps, cx)
                });
                let all = used.into_iter();
                lent.extend(all.map(|(var, path, mutable)| Lent {
                    arg: i,
                    var,
                    path,
                    mutable,
                }));
                continue;
            }
            let is_slot = open_slots.contains(&i);
            let found = self.child(n, i, cx, |c, a, cx| {
                c.argument(a, *param, (receiver, is_slot, is_of_library), known, cx)
            });
            // `v.len().min(limit)`: both are of the kind that a program wrote for one of them.
            let mut given = &n.kids[i];
            while given.kind == Kind::Ref {
                given = &given.kids[0];
            }
            let got = given.ty.get().filter(|_| param.is_open());
            let got = got.map(|t| cx.resolve(t.target()));
            if let Some(got) = got.filter(|t| t.any(&mut |t| t == U64)) {
                cx.unify(param.target(), got);
            }
            if let Some((var, path, mutable)) = found {
                lent.push(Lent {
                    arg: i,
                    var,
                    path,
                    mutable,
                });
            }
            if !cx.readings.is_empty() {
                self.settle_readings(cx);
            }
            if is_lambda {
                let around = Self::used_around(outer, mark, cx);
                lent.extend(around.into_iter().map(|a| Lent {
                    arg: i,
                    var: a.var,
                    path: a.path,
                    mutable: a.changes,
                }));
            }
        }
        marks.push(cx.mark());
        self.lent_apart(n, &lent, &marks, cx);
        let used = lent.iter().map(|l| (l.var, l.path.clone(), l.mutable));
        cx.used_by_call = used.collect();
        // What has a function `drop` is lent where anything else would be copied.
        let is_first = |l: &Lent| l.arg == 0 && self.sigs.has_destructors();
        let seen = lent.iter().find(|l| is_first(l) && !l.mutable);
        let seen = seen.map(|l| (l.var, l.path.clone(), false));
        let changed: Vec<Lent> = lent.into_iter().filter(|l| l.mutable).collect();
        for l in &changed {
            cx.note_write(l.var, &l.path, None);
        }
        let changed = changed.into_iter().map(|l| (l.var, l.path, true));
        cx.lent_to_call = changed.collect();
        if cx.lent_to_call.is_empty() {
            cx.lent_to_call.extend(seen);
        }
    }

    /// What the argument `i` of a function of the program is called for as. An `impl Into<i64>`
    /// does not say what a number is that was read, which is an `i32` unless something else says
    /// otherwise. `None` when the argument was looked at and is no such value.
    fn asked_to_convert<'a>(
        &mut self,
        n: &'a Node,
        i: usize,
        param: Ty,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let sigs = self.sigs;
        let sig = match n.target.get() {
            Some(Ty::Named(full, _)) if cx.has_kinds => sigs.function(full),
            _ => None,
        };
        if !sig.is_some_and(|s| s.converting.contains(&i)) {
            return Some(param);
        }
        if param.is_whole() {
            return Some(cx.fresh_unkinded());
        }
        if super::wide::is_literal(&n.kids[i]) {
            return Some(param);
        }
        self.child(n, i, cx, |c, a, cx| {
            let looked = c.peel(a, None, cx)?;
            if !matches!(cx.resolve(looked.ty), Ty::Unkinded(_)) {
                return Some(param);
            }
            // It has two words only once it is made one of 128 bits.
            c.mismatch(cx, a, param, super::rust_kinds::I32, "argument");
            None
        })
    }

    /// The borrows made for one call must not disturb each other.
    fn lent_apart(&mut self, n: &Node, lent: &[Lent], marks: &[usize], cx: &mut Cx<'_>) {
        for (k, l) in lent.iter().enumerate() {
            let name = cx.vars[l.var].name;
            let twice = lent[k + 1..]
                .iter()
                .find(|o| o.var == l.var && (o.mutable || l.mutable) && overlap(&o.path, &l.path));
            if let Some(o) = twice {
                let msg = format!(
                    "`{name}` is borrowed twice for one call, and one of the borrows can change it"
                );
                cx.path.push((Kind::Call, o.arg));
                self.error(cx, "E0404", &n.kids[o.arg], msg, None);
                cx.path.pop();
                return;
            }
            // The arguments before it are over when it is borrowed.
            let end = marks[marks.len() - 1];
            let arg = &n.kids[l.arg];
            let is_part = arg.kind == Kind::Ref && super::places::is_lent_part(&arg.kids[0]);
            let looks = |a: &super::context::Access| a.var == l.var && overlap(&a.path, &l.path);
            if is_part && cx.logged(marks[l.arg + 1]..end).iter().any(looks) {
                let msg = format!(
                    "a part of `{name}` is borrowed for this call while an argument after it uses `{name}`; work that argument out first"
                );
                self.error(cx, "E0404", n, msg, None);
                return;
            }
            if cx.was_changed(marks[l.arg + 1]..end, l.var, &l.path) {
                let msg = format!(
                    "`{name}` is borrowed for this call while an argument after it changes or takes it; work that argument out first"
                );
                self.error(cx, "E0404", n, msg, None);
                return;
            }
        }
    }

    /// Whether an expression is a name that stands for nothing.
    fn is_unknown(&self, n: &Node, cx: &Cx<'_>) -> bool {
        n.kind == Kind::Var
            && !n.val.contains('.')
            && cx.lookup(&n.val).is_none()
            && self.sigs.find_function(&n.val, cx.module).is_none()
            && self.sigs.find_constant(&n.val, cx.module).is_none()
    }

    /// One argument for a parameter of type `param`. Returns what it borrows, if it
    /// borrows from a variable. `receiver` is one before a dot, into a `slot` the function
    /// can put another value, and `is_of_library` says whose function it is.
    fn argument<'a>(
        &mut self,
        a: &'a Node,
        param: Ty,
        (receiver, is_slot, is_of_library): (bool, bool, bool),
        known: Option<Looked>,
        cx: &mut Cx<'a>,
    ) -> Option<(usize, String, bool)> {
        let param = cx.resolve(param);
        if matches!(param, Ty::Fn(..)) && self.is_unknown(a, cx) {
            self.unknown_function(a, &a.val, false, None, cx);
            return None;
        }
        let (target, mutable) = match param {
            Ty::Ref(t, m) => (*t, m),
            Ty::Slice(_, m) => (param, m),
            _ => {
                self.handed_over(a, param, known, cx);
                if let Some(got) = a.ty.get().filter(|_| !is_of_library) {
                    cx.goes_where_written(param, got);
                }
                return None;
            }
        };
        let looked = match known {
            Some(l) => l,
            None => {
                let hint = match target {
                    Ty::Slice(e, _) => Some(Ty::Vec(e)),
                    t => Some(t),
                };
                self.peel(a, hint, cx)?
            }
        };
        let got = cx.resolve(looked.ty);
        if let (Ty::Slice(e, false), true) = (target, self.is_chain(got)) {
            // A list is made of what is left.
            self.gone_through(a, *e, Some(looked), false, cx);
            return None;
        }
        let fits = match target {
            Ty::Slice(e, _) => {
                let items = got.element().or(got.items().filter(|_| !mutable));
                items.is_some_and(|g| cx.unify(*e, g))
            }
            _ if mutable && got.leads_as(cx.resolve(target)).is_some() => false,
            _ => self.goes_into(a, target, got, cx),
        };
        if target == Ty::String && got == Ty::Char && !mutable {
            // A character stands for the text that is made of it.
            return None;
        }
        if !fits {
            self.wrong_argument(a, param, got, &looked, cx);
            return None;
        }
        let filled = cx.resolve(target);
        let is_object = is_slot && matches!(filled, Ty::Dyn(..));
        if is_object && (got != filled || cx.is_lent_object(&looked)) {
            self.no_other_object(a, cx);
            return None;
        }
        // One that gives a place stays what it is.
        if a.kind == Kind::Ref || !matches!(a.ty.get(), Some(Ty::Ref(_, true))) {
            cx.note(a, if a.kind == Kind::Ref { param } else { got });
        }
        let inner = if a.kind == Kind::Ref { &a.kids[0] } else { a };
        // A parameter that is a `&mut` already is handed on by its name.
        let passed_on = looked.is_lent_whole(&cx.vars);
        let wrong_kind = match (a.kind == Kind::Ref, a.val == "&mut") {
            // `m.entry(k).or_default().len()` adds the entry and looks at it.
            (true, true) if receiver => false,
            (true, is_mut) => is_mut != mutable,
            _ => mutable && !receiver && !passed_on,
        };
        let is_read = cx.read_from.iter().any(|r| std::ptr::eq(*r, a));
        let is_list = matches!(
            cx.resolve(looked.ty).target(),
            Ty::Vec(_) | Ty::Slice(..) | Ty::Arr(..)
        );
        let goes_on = a.val == "&mut" && looked.spot.is_some();
        if mutable && is_read && is_list && !goes_on {
            // `count(&b"a\nb"[..])`: bytes are read from by way of a place in them.
            let cursor = Node::new(Kind::Call, "Cursor::new", vec![inner.clone()]);
            let better = Node::new(Kind::Ref, "&mut", vec![cursor]);
            let fix = self.swap(cx, a, &better, "read them with a `Cursor`".to_string());
            let msg = "the function reads from this, and bytes are read with a `Cursor`";
            self.error(cx, "E0405", a, msg.to_string(), Some(fix));
            return None;
        }
        if wrong_kind {
            let marker = if mutable { "&mut" } else { "&" };
            // `size(map.entry(key).or_default())` makes the entry, whoever looks at it then.
            let is_entry = a.val == "&mut"
                && inner.kind == Kind::Index
                && inner.kids[0].ty.get().is_some_and(|ty| is_map(ty, cx));
            let better = match is_entry {
                true => crate::parser::made_entry(a.clone()),
                false => Node::new(Kind::Ref, marker, vec![inner.clone()]),
            };
            let why = if mutable {
                "the function changes this argument"
            } else {
                "the function only looks at this argument"
            };
            let fix = self.swap(cx, a, &better, format!("pass it with `{marker}`"));
            // Whoever writes `&mut` for a function of the library expects that it changes this.
            let fix = match is_of_library && !mutable {
                true => fix.guess(),
                false => fix,
            };
            self.error(
                cx,
                "E0405",
                a,
                format!("{why}; pass it with `{marker}`"),
                Some(fix),
            );
            return None;
        }
        let spot = looked.spot.as_ref();
        // `Parser::new(text).parse()`: a value of its own, gone after the call.
        let is_stream = || {
            let modules = self.sigs.stream_modules(cx.resolve(looked.ty), &cx.bounds);
            modules.iter().any(Option::is_some)
        };
        if mutable && receiver && spot.is_none() && (self.makes_own(a) || is_stream()) {
            return None;
        }
        // `fib(80, &mut HashMap::new())`: what is written into it is gone after the call.
        if mutable && a.kind == Kind::Ref && spot.is_none() && (self.is_new(inner) || is_stream()) {
            return None;
        }
        if mutable {
            if !self.writable(a, spot, cx) {
                return None;
            }
            if let Some((var, spot)) = looked.var().zip(spot) {
                self.may_write(var, &spot.path, "changed", a, cx);
            }
        }
        let spot = spot?;
        Some((spot.var?, spot.path.clone(), mutable))
    }

    /// Whether a value that is lent was made for that: a literal, or something empty.
    fn is_new(&self, n: &Node) -> bool {
        match (n.kind, n.target.get()) {
            (Kind::StructLit | Kind::ArrayLit | Kind::ArrayRepeat | Kind::Str, _) => true,
            // The value of a struct without fields.
            (Kind::Var, _) => true,
            (Kind::Call, Some(Ty::Named(function, _))) => {
                let is_copy = matches!(function, "clone" | "format" | "std::to_string");
                is_copy
                    || function.starts_with("std::new_")
                    || self.makes_own(n)
                    || Self::makes_list(n, function)
            }
            _ => false,
        }
    }

    /// Whether a function of the library makes a list of its own, as in
    /// `&mut "abcd".chars().collect()` and `&mut v.iter().map(f).collect()`. An element that
    /// is a list itself, as `rows.max()` gives one, is a part of what it was taken from in
    /// Rust, and so is what a function such as `iter_mut` gives.
    fn makes_list(n: &Node, function: &str) -> bool {
        let of_lists = ["std::string::", "std::vec::", "std::range::", "std::iter::"];
        let made = n.ty.get();
        let is_list = matches!(made, Some(Ty::Vec(_) | Ty::Named("deque", _)));
        let first = n.kids.first().and_then(|k| k.ty.get()).map(Ty::target);
        let is_element = first.and_then(Ty::element) == made;
        let lends = function.ends_with("_mut") || function.ends_with("by_ref");
        is_list && !is_element && !lends && of_lists.iter().any(|m| function.starts_with(m))
    }

    /// Whether the value is made here by the program itself. What a function of the library
    /// gives can be the copy of something that is meant to change.
    fn makes_own(&self, a: &Node) -> bool {
        // What builds something up step by step gives itself back from each step.
        let is_builder =
            a.ty.get()
                .is_some_and(|t| matches!(t, Ty::Named("std::Command" | "std::OpenOptions", _)));
        if is_builder && a.kind == Kind::Call {
            return true;
        }
        // `File::open(path)?.read_to_string(&mut text)`: reading moves only the file that
        // is gone after the call.
        if a.ty.get() == Some(Ty::named("std::File")) {
            return true;
        }
        match (a.kind, a.target.get()) {
            (Kind::StructLit, _) => true,
            (Kind::Call, Some(Ty::Named(function, _))) => {
                function.split("::").next() != Some(crate::defs::LIBRARY)
                    && self.sigs.function(function).is_some()
            }
            _ => false,
        }
    }

    /// An argument that is handed over as a value.
    pub(super) fn handed_over<'a>(
        &mut self,
        a: &'a Node,
        param: Ty,
        known: Option<Looked>,
        cx: &mut Cx<'a>,
    ) {
        let param = cx.resolve(param);
        if let Ty::Ref(inner, true) = param {
            match Self::lends_on(a, Some(param)) {
                Some(_) => self.lent_on(a, Some(*inner), true, cx),
                None => self.expect(a, param, "argument", cx),
            };
            return;
        }
        let is_place = a.kind == Kind::Ref && a.val == "&mut";
        if matches!(param, Ty::Infer(_)) && known.is_none() && (is_place || self.passes_on(a, cx)) {
            if let Some(ty) = self.lent_on(a, None, true, cx) {
                if !is_place || !self.keeps_stream(a, ty, cx) {
                    cx.unify(param, ty);
                }
            }
            return;
        }
        cx.giving = Some(a);
        let looked = match known {
            Some(l) => Some(l),
            None => self.peel(a, Some(param), cx),
        };
        let Some(looked) = looked else {
            return;
        };
        let mut got = cx.resolve(looked.ty);
        // Known before the parameter was: a literal still takes its type.
        let is_other = param.has_point() || param.is_wide();
        if is_other && param != got && super::exprs::is_literal_for(a, param) {
            if let Some(l) = self.look(a, Some(param), cx) {
                got = l.ty;
            }
        }
        // A number is handed over and lent the same way, so a function that takes one also
        // serves where one is called with a borrow of it.
        if let (Ty::Fn(wants, _), Ty::Fn(has, ret)) = (param, got) {
            let alike = |(w, h): (&Ty, &Ty)| match (cx.resolve(*w), *h) {
                (Ty::Ref(t, false), h)
                    if h.is_scalar() && matches!(*t, Ty::Infer(_))
                        || h.is_whole() && matches!(*t, Ty::Unkinded(_)) =>
                {
                    w.to_owned()
                }
                (Ty::Ref(t, false), h) if h.is_scalar() && *t == h => w.to_owned(),
                _ => h.to_owned(),
            };
            if a.kind == Kind::Var && wants.len() == has.len() {
                let types: Vec<Ty> = wants.iter().zip(has).map(alike).collect();
                for (t, h) in types.iter().zip(has) {
                    if let Ty::Ref(t, false) = t {
                        cx.unify(**t, h.target());
                    }
                }
                got = Ty::Fn(Ty::leak_all(&types), ret);
            }
        }
        let is_read = cx.read_from.iter().any(|r| std::ptr::eq(*r, a));
        if is_read && matches!(got.target(), Ty::Vec(_) | Ty::Arr(..) | Ty::Slice(..)) {
            // `Scanner::new(text.as_bytes())`
            let inner = if a.kind == Kind::Ref { &a.kids[0] } else { a };
            let cursor = Node::new(Kind::Call, "Cursor::new", vec![inner.clone()]);
            let fix = self.swap(cx, a, &cursor, "read them with a `Cursor`".to_string());
            let msg = "the function reads from this, and bytes are read with a `Cursor`";
            self.error(cx, "E0405", a, msg.to_string(), Some(fix));
            return;
        }
        if !self.goes_into(a, param, got, cx) {
            self.wrong_argument(a, param, got, &looked, cx);
            return;
        }
        if becomes_error(param, got) {
            return;
        }
        let is_changed = a.kind == Kind::Ref && a.val == "&mut";
        if is_changed && self.keeps_stream(a, got, cx) {
            return;
        }
        if is_changed && Self::goes_on(&a.kids[0], cx) {
            cx.note(a, got);
        } else if a.kind == Kind::Ref {
            let inner = &a.kids[0];
            let owned = looked.spot.is_some() && self.sigs.is_owned(cx.resolve(got));
            let (better, how) = if owned {
                let call = Node::new(Kind::Call, "clone", vec![a.clone()]);
                (
                    call,
                    "hand over a copy, or the value itself without the `&`",
                )
            } else {
                (inner.clone(), "leave out the `&`")
            };
            let fix = self.swap(cx, a, &better, how.to_string());
            let msg = format!("the function takes the value itself, not a borrow of it; {how}");
            self.error(cx, "E0405", a, msg, Some(fix));
            return;
        }
        self.consume(a, &looked, cx);
    }

    /// Whether it is a variable that stands for something lent to be changed.
    fn is_lent_to_change(n: &Node, cx: &Cx<'_>) -> bool {
        let var = cx.lookup(&n.val).filter(|_| n.kind == Kind::Var);
        let ty = var.and_then(|v| cx.vars[v].ty).map(|t| cx.resolve(t));
        matches!(ty, Some(Ty::Ref(_, true)))
    }

    /// Reports a `&mut out` where something keeps what is written to: a copy would get it all,
    /// and `out` nothing.
    pub(super) fn keeps_stream(&mut self, a: &Node, got: Ty, cx: &Cx<'_>) -> bool {
        let modules = self
            .sigs
            .stream_modules(cx.resolve(got).target(), &cx.bounds);
        if modules.iter().all(Option::is_none) {
            return false;
        }
        let msg = "this is kept, and nothing can keep a `&mut` to something else; hand over the value itself, and take it back when it is done, as in `let out = writer.into_inner();`";
        self.error(cx, "E0403", a, msg.to_string(), None);
        true
    }

    /// `tree.sum(r)` for a `let r = 1..3;` and a function that takes an `impl RangeBounds`: what
    /// it takes are the two ends.
    fn ends_of_range(a: &Node, param: Ty, got: Ty, cx: &Cx<'_>) -> Option<Node> {
        // Whether the end is one of them is said where it was made.
        let made = cx.lookup(&a.val).and_then(|v| cx.vars[v].decl?.kids.get(1));
        made.filter(|r| r.kind == Kind::Range && r.val == "a..b")?;
        let is_end = |t: &Ty| matches!(t, Ty::Named("std::Bound", _));
        let both = param.tuple_parts()?;
        let is_one = both.len() == 2 && both.iter().all(is_end) && got.is_range();
        if !is_one || a.kind != Kind::Var {
            return None;
        }
        let end = |kind: &str, field: &str| {
            let of = Node::new(Kind::Var, format!("{}.{field}", a.val), vec![]);
            Node::new(Kind::Call, format!("Bound::{kind}"), vec![of])
        };
        let parts = [
            ("0", end("Included", "start")),
            ("1", end("Excluded", "end")),
        ];
        let parts = parts.map(|(at, v)| Node::new(Kind::FieldInit, at, vec![v]));
        Some(Node::new(
            Kind::StructLit,
            crate::types::tuple_name(2)?,
            parts.to_vec(),
        ))
    }

    fn wrong_argument(&mut self, a: &Node, param: Ty, got: Ty, looked: &Looked, cx: &mut Cx<'_>) {
        let param = cx.resolve(param);
        // An array where only a `vec` will do: say so where it is declared.
        if let (Ty::Vec(e) | Ty::Ref(&Ty::Vec(e), _), Ty::Arr(g, _)) = (param, got) {
            if cx.unify(*e, *g) {
                let vec = Ty::Vec(g);
                let decl = looked.var().and_then(|v| cx.vars[v].decl);
                let fix = self.declare_as(cx, decl, vec);
                let msg = format!("an array has a fixed length; this takes a `{}`", vec.name());
                self.error(cx, "E0201", a, msg, fix);
                return;
            }
        }
        // `number(&mut "7 8".split(' '))` where values are taken from what is handed over.
        if let (Ty::Ref(Ty::Named("deque", _), true), Ty::Vec(_)) = (param, got) {
            if let Some(fix) = self.made_deque(a, looked, cx) {
                let msg = format!("argument: expected `{}`, found a list", param.name());
                self.error(cx, "E0201", a, msg, Some(fix));
                return;
            }
        }
        // `Store::open("data")` where a `P: AsRef<Path>` or `impl Into<PathBuf>` is taken.
        if param.target() == super::PATH && got.target() == Ty::String {
            let msg = "this takes a path".to_string();
            let fix = self.made_path(a, a, cx);
            self.error(cx, "E0201", a, msg, Some(fix));
            return;
        }
        if let Some(better) = self.led_to(a, got, param, false, cx) {
            let fix = self.swap(cx, a, &better, "hand over what it leads to".to_string());
            let msg = format!(
                "argument: expected `{}`, found `{}`",
                param.name(),
                got.name()
            );
            self.error(cx, "E0201", a, msg, Some(fix));
            return;
        }
        // `checksum(&digits)` for a `Digits` that is an `AsRef<[u8]>`
        if let Some(function) = self.seen_as(got, param) {
            let inner = if a.kind == Kind::Ref { &a.kids[0] } else { a };
            let call = Node::new(Kind::Call, format!(".{function}"), vec![inner.clone()]);
            let better = Node::new(Kind::Ref, "&", vec![call]);
            let fix = self.swap(cx, a, &better, format!("hand over what `{function}` gives"));
            let msg = format!(
                "argument: expected `{}`, found `{}`",
                param.name(),
                got.name()
            );
            self.error(cx, "E0201", a, msg, Some(fix));
            return;
        }
        if let Some(better) = Self::ends_of_range(a, param, got, cx) {
            let fix = self.swap(cx, a, &better, "hand over its two ends".to_string());
            let msg = format!(
                "argument: expected `{}`, found `{}`",
                param.name(),
                got.name()
            );
            self.error(cx, "E0201", a, msg, Some(fix));
            return;
        }
        // `.limit(5)` where an `impl Into<Option<u32>>` is taken.
        if let Ty::Named("option", [inner]) = param {
            let is_plain = !matches!(got, Ty::Named("option", _));
            if is_plain && could_take(*inner, got) && !matches!(got, Ty::Infer(_)) {
                let better = Node::new(Kind::Call, "some", vec![a.clone()]);
                let fix = self.swap(cx, a, &better, "put it into a `Some`".to_string());
                let msg = format!(
                    "argument: expected `{}`, found `{}`",
                    param.name(),
                    got.name()
                );
                self.error(cx, "E0201", a, msg, Some(fix));
                return;
            }
        }
        // `join(&[name])` for a `Name` that is an `AsRef<str>`
        if let (Ty::Slice(e, false) | Ty::Vec(e), Some(own)) = (param, got.target().element()) {
            let wanted = Ty::Ref(cx.resolve(*e).leak(), false);
            if let Some(function) = self.seen_as(cx.resolve(own), wanted) {
                let list = foreign::peeled(a);
                let x = Node::new(Kind::Var, "x", vec![]);
                let seen = Node::new(Kind::Call, format!(".{function}"), vec![x]);
                let body = Node::new(Kind::Block, "", vec![seen]);
                let bind = Node::new(Kind::Bind, "x", vec![]);
                let each = Node::new(Kind::Lambda, "", vec![bind, body]);
                let all = Node::new(Kind::Call, ".map", vec![list, each]);
                let better = match param {
                    Ty::Vec(_) => all,
                    _ => Node::new(Kind::Ref, "&", vec![all]),
                };
                let how = format!("hand over what `{function}` gives for each");
                let fix = self.swap(cx, a, &better, how);
                let msg = format!(
                    "argument: expected `{}`, found `{}`",
                    param.name(),
                    got.name()
                );
                self.error(cx, "E0201", a, msg, Some(fix));
                return;
            }
        }
        // `checksum("abc")` where any `AsRef<[u8]>` is taken.
        let of_bytes = matches!(
            param,
            Ty::Slice(&super::rust_kinds::U8, false) | Ty::Vec(&super::rust_kinds::U8)
        );
        if of_bytes && got.target() == Ty::String {
            let inner = if a.kind == Kind::Ref { &a.kids[0] } else { a };
            let call = Node::new(Kind::Call, ".bytes", vec![inner.clone()]);
            let better = match param {
                Ty::Vec(_) => call,
                _ => Node::new(Kind::Ref, "&", vec![call]),
            };
            let fix = self.swap(cx, a, &better, "hand over its bytes".to_string());
            let msg = "the function takes a list of bytes, and this is a text".to_string();
            self.error(cx, "E0201", a, msg, Some(fix));
            return;
        }
        let is_parts = matches!(
            got,
            Ty::Vec(Ty::Char | Ty::String) | Ty::Named("range", [Ty::Char])
        );
        let is_joined = is_parts && matches!(param, Ty::Ref(Ty::String, false));
        // Any other borrowed parameter is not converted by a call around it.
        if matches!(param, Ty::Ref(..) | Ty::Slice(..)) && !is_joined {
            let msg = format!(
                "argument: expected `{}`, found `{}`",
                param.name(),
                got.name()
            );
            let list = |t: Ty| {
                let elem = t.element().or(t.items().filter(|_| t.is_range()));
                elem.map_or(t, |e| Ty::Vec(e.leak()))
            };
            let fix = self.made_short(cx, a, list(param.target()), list(got));
            self.error(cx, "E0201", a, msg, fix);
            return;
        }
        self.mismatch(cx, a, param, got, "argument");
    }
}

impl Looked {
    /// The whole of a parameter that is a `&mut` borrow.
    fn is_lent_whole(&self, vars: &[super::context::Var<'_>]) -> bool {
        self.spot.as_ref().is_some_and(|s| {
            s.path.is_empty()
                && s.movable == Movable::Borrowed
                && s.var.is_some_and(|v| {
                    matches!(vars[v].ty, Some(Ty::Ref(_, true) | Ty::Slice(_, true)))
                })
        })
    }
}

#[cfg(test)]
mod tests {
    /// Otherwise a list of characters would be taken for the text they make together.
    #[test]
    fn what_looks_for_a_text_looks_for_characters_too() {
        let sigs = crate::prelude::signatures().expect("the library loads");
        for (name, at) in super::PATTERNS {
            for ending in ["", "_where", "_any"] {
                let full = format!("std::string::{name}{ending}");
                let sig = sigs.function(&full);
                assert!(sig.is_some_and(|s| s.params.len() > at), "{full}");
            }
        }
    }
}
