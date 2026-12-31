//! The functions the compiler knows by name, which take values of any type, and
//! the raw operations the library is built from.

use crate::ast::{int_value, Kind, Node};
use crate::defs::{builtin_name, module_of, Asks, LIBRARY};
use crate::pe::CALL_WORDS;
use crate::template::{self, Base, Piece};
use crate::types::{
    is_error, Ty, Whole, BIG, BUILTIN_TYPES, ERROR, I128, JSON_VALUE, LEN, ORDERING, SEALED_TYPES,
    U128,
};

use super::context::Cx;
use super::formats::has_no_signs;
use super::places::Looked;
use super::Checker;

/// A raw operation on words: what it takes and what it gives.
pub(crate) struct RawOp {
    pub(crate) params: &'static [Ty],
    pub(crate) ret: Ty,
}

const WORD: Ty = Ty::I64;

/// The type of what the function `to_..` gives, if `name` is one that makes numbers.
pub(crate) fn number_type(name: &str) -> Option<Ty> {
    match name.strip_prefix("to_")? {
        "f64" => Some(Ty::F64),
        "f32" => Some(Ty::F32),
        "i64" => Some(Ty::I64),
        "u128" => Some(U128),
        "i128" => Some(I128),
        kind => Whole::of_name(kind).map(Ty::Int),
    }
}

/// The raw operations of the library that have fixed types.
pub(crate) fn raw_op(name: &str) -> Option<RawOp> {
    let (params, ret): (&'static [Ty], Ty) = match name {
        "__peek" | "__peek8" => (&[WORD], WORD),
        "__poke" | "__poke8" => (&[WORD, WORD], Ty::Unit),
        "__system" => (&[WORD; 8], WORD),
        "__call" => (&[WORD; CALL_WORDS], WORD),
        "__foreign" => (&[Ty::String, Ty::String], WORD),
        "__heap" | "__shared" => (&[], WORD),
        "__threads" => (&[], Ty::Bool),
        "__exchange" | "__fetch_add" => (&[WORD; 2], WORD),
        "__exchange_if" => (&[WORD; 3], WORD),
        "__look" => (&[WORD], WORD),
        "__pause" => (&[], Ty::Unit),
        "__start_thread" => (&[WORD; 5], WORD),
        "__sqrt" => (&[Ty::F64], Ty::F64),
        "__mul_mod" => (&[WORD; 3], WORD),
        // The upper half of the product of two numbers without a sign; `low` and `high` as one
        // number of 128 bits divided by `m`, for `m, low, high` with `high` less than `m`.
        "__high" => (&[WORD; 2], WORD),
        "__divide" => (&[WORD; 3], WORD),
        _ => return None,
    };
    Some(RawOp { params, ret })
}

impl<'s> Checker<'s> {
    /// A call of a function the compiler knows. `None` when `name` is not one after
    /// all.
    pub(super) fn special<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        let result = match name {
            "some" | "none" | "ok" | "err" => return None,
            "print" | "eprint" => {
                self.need_effect(cx, n, name, "io");
                if !n.kids.is_empty() {
                    self.message(n, 0, cx);
                }
                Some(Ty::Unit)
            }
            "print_text" => {
                self.need_effect(cx, n, name, "io");
                if n.kids.len() > 1 && n.kids[0].kind == Kind::Str {
                    let text = Node::new(Kind::Call, "format", n.kids.clone());
                    let better = Node::new(Kind::Call, name, vec![text]);
                    let how = "put the text together with `format`".to_string();
                    let fix = self.swap(cx, n, &better, how.clone());
                    let msg = format!("`{name}` writes one string; {how}");
                    self.error(cx, "E0202", n, msg, Some(fix));
                    return Some(None);
                }
                self.takes(n, name, 1, cx).and_then(|()| {
                    let l = self.lend_value(n, 0, None, cx)?;
                    let ty = cx.resolve(l.ty);
                    if ty != Ty::String {
                        self.child(n, 0, cx, |c, a, cx| {
                            c.mismatch(cx, a, Ty::String, ty, "argument");
                        });
                    }
                    Some(Ty::Unit)
                })
            }
            "format" => self.at_least(n, name, 1, cx).map(|()| {
                self.message(n, 0, cx);
                Ty::String
            }),
            "to_string" => self.takes(n, name, 1, cx).map(|()| {
                self.shown(n, 0, cx);
                Ty::String
            }),
            "panic" => self.at_least(n, name, 1, cx).map(|()| {
                self.message(n, 0, cx);
                cx.stop();
                cx.fresh_never()
            }),
            "exit" => {
                self.need_effect(cx, n, name, "io");
                self.takes(n, name, 1, cx).map(|()| {
                    let code = if cx.has_kinds {
                        super::rust_kinds::I32
                    } else {
                        Ty::I64
                    };
                    self.child(n, 0, cx, |c, a, cx| c.expect(a, code, "exit code", cx));
                    cx.stop();
                    cx.fresh_never()
                })
            }
            "assert" => self.at_least(n, name, 1, cx).map(|()| {
                self.child(n, 0, cx, |c, a, cx| c.expect(a, Ty::Bool, "condition", cx));
                if n.kids.len() > 1 {
                    self.message(n, 1, cx);
                }
                Ty::Unit
            }),
            "assert_eq" => self.at_least(n, name, 2, cx).map(|()| {
                self.same_values(n, cx);
                if n.kids.len() > 2 {
                    self.message(n, 2, cx);
                }
                Ty::Unit
            }),
            "len" => self.takes(n, name, 1, cx).and_then(|()| self.length(n, cx)),
            "clone" => self.takes(n, name, 1, cx).and_then(|()| {
                let looked = self.lend(n, 0, want, cx)?;
                self.no_copy_of_state(&n.kids[0], cx)?;
                // A copy of an `arc` shares the same thing, and one of a lock that is held is
                // a copy of what it keeps.
                let looked = self.through_until(&n.kids[0], looked, cx, |ty| {
                    matches!(ty, Ty::Named("arc", _))
                });
                let ty = cx.resolve(looked.ty);
                if self.only_here(n, ty, true, cx) {
                    return None;
                }
                match n.val == ".clone" && self.sigs.with_drop(ty).is_some() {
                    true => self.is_copied(n, ty, cx)?,
                    false => self.has_copy(n, ty, cx)?,
                }
                Some(match ty.element() {
                    Some(e) => Ty::Vec(e.leak()),
                    None => ty,
                })
            }),
            _ if number_type(name).is_some() => self
                .takes(n, name, 1, cx)
                .and_then(|()| self.conversion(n, name, want, cx)),
            _ => return self.raw(n, name, want, cx),
        };
        cx.peeled = None;
        if result.is_some() {
            cx.note_target(n, builtin_name(name), &[]);
        }
        Some(result)
    }

    fn takes(&mut self, n: &Node, name: &str, count: usize, cx: &Cx<'_>) -> Option<()> {
        if n.kids.len() == count {
            return Some(());
        }
        let msg = format!("`{name}` takes {count} argument(s), found {}", n.kids.len());
        self.error(cx, "E0202", n, msg, None);
        None
    }

    fn at_least(&mut self, n: &Node, name: &str, count: usize, cx: &Cx<'_>) -> Option<()> {
        if n.kids.len() >= count {
            return Some(());
        }
        let msg = format!(
            "`{name}` takes at least {count} argument(s), found {}",
            n.kids.len()
        );
        self.error(cx, "E0202", n, msg, None);
        None
    }

    /// Looks at an argument, with or without `&` in front of it.
    fn lend<'a>(
        &mut self,
        n: &'a Node,
        i: usize,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Looked> {
        if let Some(looked) = cx.peeled.take().filter(|_| i == 0) {
            return Some(looked);
        }
        self.child(n, i, cx, |c, a, cx| c.peel(a, want, cx))
    }

    /// The same for the value itself, where a handle stands for what is behind it.
    fn lend_value<'a>(
        &mut self,
        n: &'a Node,
        i: usize,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Looked> {
        let looked = self.lend(n, i, want, cx)?;
        Some(self.through(&n.kids[i], looked, cx))
    }

    /// Reports a copy of something that cannot have one.
    fn has_copy(&mut self, n: &Node, ty: Ty, cx: &Cx<'_>) -> Option<()> {
        let Some(only) = self.sigs.without_copy(ty) else {
            return Some(());
        };
        let msg = match self.sigs.copier(only) {
            Some(_) => format!(
                "`{0}` has a `clone` of its own that does more than to copy, so it is only called where the program says so, as in `x.clone()`; here a copy of a `{0}` would be made without that",
                only.name()
            ),
            None => format!(
                "there is no copy of a `{}`, which has one owner; to share it, keep it in an `Arc` and copy that",
                only.name()
            ),
        };
        self.error(cx, "E0201", n, msg, None);
        None
    }

    /// Reports a `x.clone()` of something that has a type with a function `drop` or a `clone` of
    /// its own in it, and also something of which there is no copy at all.
    fn is_copied(&mut self, n: &Node, ty: Ty, cx: &Cx<'_>) -> Option<()> {
        match self.sigs.never_copied(ty) {
            Some(only) => self.has_copy(n, only, cx),
            None => Some(()),
        }
    }

    /// An argument that is written out for a reader.
    fn shown<'a>(&mut self, n: &'a Node, i: usize, cx: &mut Cx<'a>) -> Option<Looked> {
        let looked = self.lend_value(n, i, None, cx)?;
        let ty = cx.resolve(looked.ty);
        if matches!(ty, Ty::Unit | Ty::Fn(..)) {
            let msg = format!("a value of type `{}` cannot be printed", ty.name());
            cx.path.push((n.kind, i));
            self.error(cx, "E0207", &n.kids[i], msg, None);
            cx.path.pop();
            return None;
        }
        // A type of the program that has a function `next` is a value like any other.
        let is_own = matches!(ty.target(), Ty::Named(name, _)
            if !BUILTIN_TYPES.contains(&name) && module_of(name) != LIBRARY);
        if self.is_chain(ty) && !is_own && !self.sigs.runtime {
            let msg = "what gives its values one by one, as `a..` does, cannot be printed; `.collect()` makes a list of them, if there is an end to them";
            cx.path.push((n.kind, i));
            self.error(cx, "E0207", &n.kids[i], msg.to_string(), None);
            cx.path.pop();
            return None;
        }
        cx.path.push((n.kind, i));
        let is_fine = self.can_be_shown(&n.kids[i], ty, cx);
        cx.path.pop();
        if !is_fine {
            return None;
        }
        Some(Looked { ty, ..looked })
    }

    /// The types of all arguments from `from` on, which are written out together.
    fn all_shown<'a>(&mut self, n: &'a Node, from: usize, cx: &mut Cx<'a>) -> Vec<Option<Ty>> {
        let mut operands = Vec::new();
        let types = (from..n.kids.len())
            .map(|i| {
                let looked = self.shown(n, i, cx)?;
                // Nobody has asked for the values yet, and there may be no end to them.
                if self.only_here(&n.kids[i], looked.ty, true, cx) {
                    return None;
                }
                operands.extend(looked.operand(i, cx));
                Some(looked.ty)
            })
            .collect();
        self.undisturbed(n, &operands, cx);
        types
    }

    fn length<'a>(&mut self, n: &'a Node, cx: &mut Cx<'a>) -> Option<Ty> {
        let looked = self.lend_value(n, 0, None, cx)?;
        let ty = cx.resolve(looked.ty);
        // `numbers.count()` takes them all.
        if self.is_chain(ty) && n.val.starts_with('.') {
            let elem = self.values_of(ty)?;
            self.child(n, 0, cx, |c, a, cx| {
                c.gone_through(a, elem, Some(looked), false, cx)
            });
            return Some(LEN);
        }
        let has_length = ty.element().is_some()
            || ty == Ty::String
            || matches!(ty, Ty::Named(name, _) if SEALED_TYPES.contains(&name) && ty != BIG && !ty.is_wide() && !is_error(name))
                && ty.handle().is_none();
        if !has_length {
            let msg = format!(
                "`len` takes a `vec`, an array, a string or a `map`, found `{}`",
                ty.name()
            );
            self.error(cx, "E0201", n, msg, None);
            return None;
        }
        Some(LEN)
    }

    fn conversion<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        // A literal that only a `u64` has room for.
        let number = &n.kids[0];
        let is_beyond = number.kind == Kind::Int && int_value(&number.val).is_some_and(|v| v < 0);
        if want == Some(Ty::I64) && is_beyond && name == "to_u64" {
            let msg = "this number is out of range for i64".to_string();
            self.error(cx, "E0003", n, msg, None);
            return None;
        }
        // `let x: u128 = 0xffff_ffff_ffff_ffff;`
        if let Some(wide) = want.filter(|t| t.is_wide() && is_beyond && name == "to_u64") {
            cx.note(number, wide);
            return Some(wide);
        }
        let to = number_type(name)?;
        let is_wide = |t: Ty| t.is_wide() && super::wide::is_literal(number);
        let hint = Some(to).filter(|t| *t == Ty::F32 || is_wide(*t));
        let looked = self.lend_value(n, 0, hint, cx)?;
        let ty = cx.resolve(looked.ty);
        if matches!(ty, Ty::String | BIG) || ty.is_wide() {
            return Some(to);
        }
        if ty.is_scalar() && !(to.has_point() && matches!(ty, Ty::Bool | Ty::Char)) {
            return Some(to);
        }
        if (to.is_whole() || to.is_wide()) && (ty == ORDERING || self.is_choice(ty)) {
            return Some(to);
        }
        let msg = format!("`{name}` takes a number or a string, found `{}`", ty.name());
        self.error(cx, "E0201", n, msg, None);
        None
    }

    /// Whether it is an enum whose variants hold nothing, so that each is as good as a number.
    fn is_choice(&self, ty: Ty) -> bool {
        let Ty::Named(name, _) = ty else {
            return false;
        };
        let def = self.sigs.type_def(name).filter(|d| d.is_enum);
        !BUILTIN_TYPES.contains(&name)
            && def.is_some_and(|d| d.members.iter().all(|m| m.slots.is_empty()))
    }

    /// The two values of `assert_eq`.
    fn same_values<'a>(&mut self, n: &'a Node, cx: &mut Cx<'a>) {
        let left = self.lend_value(n, 0, None, cx);
        let first = left.as_ref().and_then(|l| l.operand(0, cx));
        let left = left.map(|l| cx.resolve(l.ty));
        let right = self.lend_value(n, 1, left, cx).map(|l| l.ty);
        self.undisturbed(n, first.as_slice(), cx);
        if let (Some(l), Some(r)) = (left, right) {
            self.operand_types(n, "==", l, r, 1, cx);
        }
    }

    // ---- templates --------------------------------------------------------

    /// What `print`, `format`, `panic` and `assert` say: a template and its values,
    /// or one value of any type.
    fn message<'a>(&mut self, n: &'a Node, from: usize, cx: &mut Cx<'a>) {
        let first = &n.kids[from];
        let values = n.kids.len() - from - 1;
        if first.kind != Kind::Str {
            self.all_shown(n, from, cx);
            if values > 0 {
                let msg = "to print several values, start with a template such as `\"{} {}\"`"
                    .to_string();
                self.error(cx, "E0212", n, msg, None);
            }
            return;
        }
        cx.note(first, Ty::String);
        let types = self.all_shown(n, from + 1, cx);
        let pieces = match template::parse(&first.val) {
            Ok(p) => p,
            Err(msg) => {
                let fix = self.template_fix(n, from, cx);
                self.error(cx, "E0212", n, msg, fix);
                return;
            }
        };
        let specs: Vec<template::Spec> = pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Value(s) => Some(*s),
                Piece::Text(_) => None,
            })
            .collect();
        // `{1} {0}`: each value is for the placeholders with its number.
        let has_numbers = specs.iter().any(|s| s.at.is_some());
        let is_there = |s: &template::Spec| s.at.is_some_and(|at| (at as usize) < values);
        if has_numbers && !(template::is_even(&pieces) && specs.iter().all(is_there)) {
            let msg = "a template has a number in every placeholder or in none, and there is a value for each";
            self.error(cx, "E0212", n, msg.to_string(), None);
            return;
        }
        let takes: usize = specs.iter().map(template::Spec::takes).sum();
        if takes != values && !has_numbers {
            let msg =
                format!("the template has {takes} placeholder(s) `{{}}` for {values} value(s)");
            self.error(cx, "E0212", n, msg, None);
            return;
        }
        // Widths and digits come before the value they are for.
        let mut roles = Vec::with_capacity(values);
        for spec in &specs {
            roles.extend(std::iter::repeat_n(None, spec.takes() - 1));
            roles.push(Some(spec));
        }
        for (i, spec) in roles.into_iter().enumerate() {
            let i = spec.and_then(|s| s.at).map_or(i, |at| at as usize);
            let ty = types.get(i).copied().flatten();
            let Some(spec) = spec else {
                ty.into_iter().for_each(|t| cx.counts(t));
                if ty.is_some_and(|t| !t.is_whole() && !matches!(t, Ty::Infer(_))) {
                    let msg = "how wide a value is written is an `i64`".to_string();
                    self.error(cx, "E0212", &n.kids[from + 1 + i], msg, None);
                }
                continue;
            };
            // The function of a type says itself what it makes of all this, if anything.
            let asks = ty.filter(|_| !spec.quoted);
            let asks = asks.and_then(|t| self.asks_of(t.target(), spec.base));
            if asks.is_some_and(|a| a != Asks::HandsOn) {
                continue;
            }
            // With `{:?}` they are for the numbers inside of a value.
            let is_inside = spec.quoted && ty.is_some_and(|t| self.numbers_inside(t));
            let wrong = match ty {
                Some(Ty::Infer(_)) | None => None,
                Some(ty)
                    if (spec.digits.is_some() || spec.given_digits)
                        && !ty.has_point()
                        // It says itself what it makes of them, once it is known.
                        && !matches!(ty.target(), Ty::Param(_))
                        // A text and a truth value are cut to so many characters.
                        && !matches!(ty.target(), Ty::String | Ty::Bool)
                        && !is_inside =>
                {
                    Some(("{:.2}", "f64", ty))
                }
                // How many digits a negative number has there depends on its type.
                // What it stands for is known where the function is called.
                Some(ty) if spec.base.is_some() && matches!(ty.target(), Ty::Param(_)) => None,
                Some(ty) if spec.base.is_some_and(Base::is_exponent) => {
                    let fits = ty.has_point() || ty.is_whole() || ty.is_wide();
                    (!fits).then_some(("{:e}", "f64", ty))
                }
                Some(ty)
                    if spec.base.is_some()
                        && !ty.is_whole()
                        && !ty.is_wide()
                        && !(spec.quoted && has_no_signs(ty)) =>
                {
                    Some(("{:x}", "i64", ty))
                }
                Some(ty) if spec.plus && !ty.is_whole() && !ty.has_point() && !ty.is_wide() => {
                    Some(("{:+}", "i64", ty))
                }
                _ => None,
            };
            let is_number =
                |t: Ty| t.is_whole() || t.has_point() || t.is_wide() || matches!(t, Ty::Bool | BIG);
            let has_width = spec.width > 0 || spec.given_width;
            let has_own = |t: Ty| match t {
                // Any error, of which only the texts are there.
                ERROR => true,
                // It is padded as a text is.
                Ty::Named("std::Ipv4Addr", _) => false,
                Ty::Named(name, _) => {
                    !BUILTIN_TYPES.contains(&name)
                        && self.sigs.function(&format!("{name}::to_string")).is_some()
                }
                // Which type it is, and what that one makes of a width, is not known here.
                Ty::Dyn(..) => true,

                _ => false,
            };
            let unclear = ty.map(|t| t.target()).filter(|t| {
                has_width
                    && !t.is_open()
                    && !is_number(*t)
                    && (spec.quoted && !self.numbers_inside(*t) || !spec.quoted && has_own(*t))
            });
            if let Some(ty) = unclear {
                let at = from + 1 + i;
                let how = if spec.quoted { "{x:?}" } else { "{x}" };
                let msg = format!(
                    "a width is for a text or a number, and this is a `{}`; make a text of it first: `let text = format(\"{how}\");`",
                    ty.name()
                );
                cx.path.push((n.kind, at));
                self.error(cx, "E0212", &n.kids[at], msg, None);
                cx.path.pop();
            }
            if spec.quoted && ty.is_some_and(|t| t.target() == Ty::named(JSON_VALUE)) {
                let at = from + 1 + i;
                let msg = "a JSON value is written as its text by `{}`; `{:?}` is not for it";
                cx.path.push((n.kind, at));
                self.error(cx, "E0212", &n.kids[at], msg.to_string(), None);
                cx.path.pop();
            }
            if let Some((what, takes, ty)) = wrong {
                let at = from + 1 + i;
                let msg = format!("`{what}` writes an `{takes}`, found `{}`", ty.name());
                cx.path.push((n.kind, at));
                self.error(cx, "E0212", &n.kids[at], msg, None);
                cx.path.pop();
            }
        }
    }

    /// What the function of a type of the program that gives its text makes of a width and the
    /// like, if the type has such a function.
    fn asks_of(&self, ty: Ty, base: Option<Base>) -> Option<Asks> {
        let Ty::Named(name, _) = ty else {
            return None;
        };
        let is_own = !BUILTIN_TYPES.contains(&name) && module_of(name) != LIBRARY;
        let function = base.map_or("to_string", crate::defs::format_function);
        let text = is_own.then(|| self.sigs.function(&format!("{name}::{function}")));
        text.flatten().map(|f| f.asks)
    }

    /// Only the builtins that write text fill in `{name}`. Anywhere else it would
    /// stay as it is without a word about it.
    pub(super) fn no_template(&mut self, n: &Node, cx: &Cx<'_>) {
        // One with an escaped brace is not meant as a template.
        if !n.val.contains('{') || template::filled(n).is_some() {
            return;
        }
        let is_known = |path: &str| {
            let root = path.split('.').next().unwrap_or(path);
            cx.lookup(root).is_some() || self.sigs.find_constant(root, cx.module).is_some()
        };
        let Some((template, values)) = template::meant(&n.val, is_known) else {
            return;
        };
        let msg = format!(
            "`{{{}}}` is not filled in, because of the other braces in this text; write those that are meant to stay as `{{{{` and `}}}}`, or this one as `\\{{`",
            crate::printer::print_snippet(&values[0])
        );
        let args = std::iter::once(Node::new(Kind::Str, template, vec![])).chain(values);
        let call = Node::new(Kind::Call, "format", args.collect());
        let fix = self.swap(cx, n, &call, "double the other braces".to_string());
        self.error(cx, "E0212", n, msg, Some(fix));
    }

    /// The call with the braces of its template doubled, for one that has no values.
    fn template_fix(&self, n: &Node, from: usize, cx: &Cx<'_>) -> Option<crate::diag::Fix> {
        if n.kids.len() > from + 1 {
            return None;
        }
        let mut fixed = n.clone();
        fixed.kids[from].val = template::escape(&n.kids[from].val);
        let description = "double the braces to print them as they are";
        let fix = self.swap(cx, n, &fixed, description.to_string());
        // `{0}` is the first value in other languages.
        let is_position = n.kids[from].val.split('{').any(|p| {
            let digits = p.chars().take_while(char::is_ascii_digit).count();
            digits > 0 && p[digits..].starts_with(['}', ':'])
        });
        Some(if is_position { fix.guess() } else { fix })
    }

    // ---- raw operations of the library ------------------------------------

    fn raw<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Option<Ty>> {
        if !self.sigs.runtime {
            return None;
        }
        if let Some(op) = raw_op(name) {
            if n.kids.len() != op.params.len() {
                self.takes(n, name, op.params.len(), cx);
                return Some(None);
            }
            for (i, want) in op.params.iter().enumerate() {
                self.child(n, i, cx, |c, a, cx| c.expect(a, *want, "argument", cx));
            }
            cx.note_target(n, name, &[]);
            return Some(Some(op.ret));
        }
        let ret = match name {
            // The word a value of one word is, whatever its type; where a value that
            // was borrowed to be changed lies; the bytes from one element of a list
            // to the next.
            "__word" | "__at" | "__stride" | "__type_id" | "__hash" | "__kind_shown" => {
                self.lend(n, 0, None, cx);
                Ty::I64
            }
            // Whether the elements of a list, or else the value itself, have to be
            // freed.
            "__owns" => {
                self.lend(n, 0, None, cx);
                Ty::Bool
            }
            // Writes a value the way `print` does, at the end of a string, and gives
            // the word the string has then. For `__show` it is part of another value.
            "__show" | "__show_plain" | "__feed" => {
                self.child(n, 0, cx, |c, a, cx| c.expect(a, WORD, "string", cx));
                self.lend(n, 1, None, cx);
                Ty::I64
            }
            // The same for a placeholder of the kind that the third one says, a number as it is
            // written, with the digits after the point.
            "__show_in_kind" => {
                self.child(n, 0, cx, |c, a, cx| c.expect(a, WORD, "string", cx));
                self.lend(n, 1, None, cx);
                self.child(n, 2, cx, |c, a, cx| c.expect(a, Ty::I64, "kind", cx));
                self.child(n, 3, cx, |c, a, cx| c.expect(a, Ty::I64, "digits", cx));
                Ty::I64
            }
            // Writes a value as JSON at the end of a string, and gives the word the
            // string has then.
            "__to_json" => {
                self.child(n, 0, cx, |c, a, cx| c.expect(a, WORD, "string", cx));
                self.lend(n, 1, None, cx);
                Ty::I64
            }
            // Reads a JSON value as the `option` of the type its place calls for.
            "__read_as" => {
                self.lend(n, 0, None, cx);
                self.child(n, 1, cx, |c, a, cx| c.expect(a, WORD, "address", cx));
                match want {
                    Some(t) => t,
                    None => cx.fresh(),
                }
            }
            // Frees what an element of the list owns that lies at an address.
            "__drop_at" => {
                self.child(n, 0, cx, |c, a, cx| c.expect(a, WORD, "address", cx));
                self.lend(n, 1, None, cx);
                Ty::Unit
            }
            // Moves a value into memory.
            "__put_value" => {
                self.child(n, 0, cx, |c, a, cx| c.expect(a, WORD, "address", cx));
                self.child(n, 1, cx, |c, a, cx| c.value(a, None, cx));
                Ty::Unit
            }
            // How two values stand to each other: below 0, 0 or above it, and the least
            // number there is for two that stand in no order.
            "__order" => {
                let left = self.lend(n, 0, None, cx).map(|l| l.ty);
                self.lend(n, 1, left, cx);
                Ty::I64
            }
            // `a + b` and `a * b` for numbers of either kind.
            "__plus" | "__times" => {
                let left = self.lend(n, 0, None, cx).map(|l| l.ty);
                self.lend(n, 1, left, cx);
                left.unwrap_or(Ty::I64)
            }
            // A whole number as a number of the type its place calls for, for `__fit` as `as`
            // does it.
            "__number" | "__fit" => {
                self.child(n, 0, cx, |c, a, cx| c.expect(a, WORD, "number", cx));
                match want {
                    Some(t) => t,
                    None => cx.fresh(),
                }
            }
            // Whether an answer to the question which of two values comes first says that
            // it is the first one, or the second one, and whether a function answers it so.
            "__before" | "__after" | "__gives_order" => {
                self.lend(n, 0, None, cx);
                Ty::Bool
            }
            // An empty value of the type its place calls for, and the number a string is.
            "__source" => {
                self.lend(n, 0, None, cx);
                Ty::with_args("option", &[ERROR])
            }
            // A copy of the value that knows its type, and how the types of values made in that way
            // are told apart: by the address of what comes with one.
            "__kept" => {
                self.lend(n, 0, None, cx);
                crate::traits::KEPT
            }
            "__table_of" => {
                self.lend(n, 0, None, cx);
                Ty::I64
            }
            "__start" | "__unset" | "__parsed" | "__tried" => {
                for i in 0..n.kids.len() {
                    self.lend(n, i, None, cx);
                }
                match want {
                    Some(t) => t,
                    None => cx.fresh(),
                }
            }
            "__forget" => {
                self.child(n, 0, cx, |c, a, cx| c.value(a, None, cx));
                Ty::Unit
            }
            // Moves a value out of memory, and makes a word a value. Their type is
            // what their place calls for.
            "__take_value" | "__own" => {
                self.child(n, 0, cx, |c, a, cx| c.expect(a, WORD, "address", cx));
                match want {
                    Some(t) => t,
                    None => cx.fresh(),
                }
            }
            _ => return None,
        };
        cx.note_target(n, name, &[]);
        Some(Some(ret))
    }
}
