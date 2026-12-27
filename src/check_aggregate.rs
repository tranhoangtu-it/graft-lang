//! Checker rules for text and arrays: literals, indexing, borrowing and the
//! limits that keep every frame small. The memory model is simple on purpose:
//! an array lives in the frame that declares it and callees may only borrow it
//! for the duration of one call, so nothing can dangle.

use crate::ast::{child_label, Kind, Node};
use crate::check::{make_mutable_fix, Checker, FnCx, Signatures};
use crate::check_struct::scalar_count;
use crate::diag::Fix;
use crate::patch::PatchOp;
use crate::printer;
use crate::suggest::suggest;
use crate::types::{Elem, Ty};

/// Most array elements one function may declare, summed over its `let`s, plus the
/// scalars of every struct result its calls produce (each call site has a temporary
/// array for them).
pub const MAX_FRAME_ELEMS: u64 = 65_536;

/// Array elements a `let` of this node declares, 0 if it declares none.
fn declared_elems(n: &Node) -> u64 {
    if !matches!(n.kind, Kind::Let | Kind::LetMut) {
        return 0;
    }
    let init = &n.kids[1];
    match init.kind {
        Kind::ArrayLit => init.kids.len() as u64,
        Kind::ArrayRepeat => init.kids[1].val.parse().unwrap_or(0),
        _ => 0,
    }
}

/// Scalars of the struct a call to a struct-returning function leaves in its
/// temporary array, 0 for any other node.
fn result_elems(n: &Node, sigs: &Signatures) -> u64 {
    match (n.kind, sigs.fn_types(&n.val)) {
        (Kind::Call, Some((_, Ty::Struct(name)))) => {
            scalar_count(&sigs.structs, name).unwrap_or(0) as u64
        }
        _ => 0,
    }
}

fn total_elems(n: &Node, sigs: &Signatures) -> u64 {
    declared_elems(n)
        + result_elems(n, sigs)
        + n.kids.iter().map(|k| total_elems(k, sigs)).sum::<u64>()
}

fn elem_of(t: Ty) -> Option<Elem> {
    match t {
        Ty::I64 => Some(Elem::I64),
        Ty::Bool => Some(Elem::Bool),
        _ => None,
    }
}

impl Checker<'_> {
    /// Types that are only allowed in some positions: arrays cannot be
    /// parameters or results, borrows cannot be results.
    pub(crate) fn check_signature_types(&mut self, f: &Node) {
        for (i, p) in f.kids[0].kids.iter().enumerate() {
            let ty = &p.kids[0];
            self.check_type_known(ty, format!("{}/params/{i}/type", f.val));
            if let Some(Ty::Arr(e, _)) = Ty::parse(&ty.val) {
                let path = format!("{}/params/{i}/type", f.val);
                let msg = format!(
                    "parameter `{}` cannot be an array; take a borrow `&[{}]` or `&mut [{}]`",
                    p.val,
                    e.name(),
                    e.name()
                );
                let fix = Fix {
                    description: format!("borrow instead: `&[{}]`", e.name()),
                    patch: vec![PatchOp::replace(
                        path.clone(),
                        ty.hash(),
                        format!("&[{}]", e.name()),
                    )],
                };
                self.emit("E0401", msg, ty.span, path, Some(fix));
            }
        }
        let ret = &f.kids[1];
        self.check_type_known(ret, format!("{}/ret", f.val));
        if matches!(
            Ty::parse(&ret.val),
            Some(Ty::Arr(..) | Ty::Slice(..) | Ty::StrRef)
        ) {
            let msg = "a function cannot return an array or a borrow; keep the array in the caller and pass `&mut` to fill it".to_string();
            self.emit("E0401", msg, ret.span, format!("{}/ret", f.val), None);
        }
    }

    pub(crate) fn check_frame_size(&mut self, f: &Node) {
        let total = total_elems(&f.kids[3], self.sigs);
        if total > MAX_FRAME_ELEMS {
            let msg = format!(
                "function `{}` declares {total} array elements in total (struct results count their scalars); the limit is {MAX_FRAME_ELEMS}",
                f.val
            );
            self.emit("E0409", msg, f.span, f.val.clone(), None);
        }
    }

    /// `[a, b, c]` or `[value; n]`: an array of `i64` or `bool`.
    pub(crate) fn array_value(&mut self, n: &Node, cx: &mut FnCx<'_>) -> Option<Ty> {
        let (checked, len) = if n.kind == Kind::ArrayRepeat {
            (1, n.kids[1].val.parse::<u32>().unwrap_or(0))
        } else {
            (n.kids.len(), n.kids.len() as u32)
        };
        let types: Vec<Option<Ty>> = (0..checked).map(|i| self.sub(n, i, cx)).collect();
        let (first_at, first) = types
            .iter()
            .enumerate()
            .find_map(|(i, t)| t.map(|t| (i, t)))?;
        let Some(elem) = elem_of(first) else {
            let msg = format!(
                "array elements must be `i64` or `bool`, found `{}`",
                first.name()
            );
            self.error_at_child(cx, n, first_at, "E0408", msg);
            return None;
        };
        for (i, t) in types.iter().enumerate() {
            if let Some(t) = t {
                if *t != first {
                    self.mismatch(cx, n, i, first, *t, "array element");
                }
            }
        }
        Some(Ty::Arr(elem, len))
    }

    fn unknown_variable(&mut self, cx: &FnCx<'_>, at: &Node, name: &Node, path: String) {
        let fix = suggest(&name.val, cx.names_in_scope().iter().map(String::as_str)).map(|best| {
            let mut renamed = at.clone();
            renamed.val = best.clone();
            if name.kind == Kind::Var && at.kind == Kind::Ref {
                renamed.val = at.val.clone();
                renamed.kids[0].val = best.clone();
            }
            Fix {
                description: format!("did you mean `{best}`?"),
                patch: vec![PatchOp::replace(
                    path.clone(),
                    at.hash(),
                    printer::print_snippet(&renamed),
                )],
            }
        });
        let msg = format!("unknown variable `{}`", name.val);
        self.emit("E0101", msg, at.span, path, fix);
    }

    fn not_indexable(&mut self, name: &str, ty: Ty, node: &Node, path: String) {
        let hint = if ty == Ty::Text {
            "; read a byte with `byte_at(text, i)`"
        } else {
            ""
        };
        let msg = format!("cannot index `{name}`: it is `{}`{hint}", ty.name());
        self.emit("E0407", msg, node.span, path, None);
    }

    /// `name[index]` as a value: the element type.
    pub(crate) fn index_expr(&mut self, n: &Node, cx: &mut FnCx<'_>) -> Option<Ty> {
        self.sub_expect(n, 0, Ty::I64, "index", cx);
        let Some(info) = cx.lookup(&n.val).map(|v| v.ty) else {
            self.unknown_variable(cx, n, n, cx.path_str());
            return None;
        };
        let ty = info?;
        match ty.element() {
            Some(e) => Some(e.ty()),
            None => {
                self.not_indexable(&n.val, ty, n, cx.path_str());
                None
            }
        }
    }

    /// `name[index] = value;`
    pub(crate) fn assign_index(&mut self, s: &Node, cx: &mut FnCx<'_>) {
        self.sub_expect(s, 0, Ty::I64, "index", cx);
        let value = self.sub(s, 1, cx);
        let Some(info) = cx.lookup(&s.val).map(|v| (v.ty, v.mutable, v.decl.clone())) else {
            self.unknown_variable(cx, s, s, cx.path_str());
            return;
        };
        let (Some(ty), mutable, decl) = info else {
            return;
        };
        let Some(elem) = ty.element() else {
            self.not_indexable(&s.val, ty, s, cx.path_str());
            return;
        };
        match ty {
            Ty::Arr(..) if !mutable => {
                let fix = decl.as_deref().and_then(|d| make_mutable_fix(cx.f, d));
                let msg = format!(
                    "cannot assign to `{}[..]`: `{}` was not declared with `let mut`",
                    s.val, s.val
                );
                self.emit("E0203", msg, s.span, cx.path_str(), fix);
            }
            Ty::Slice(_, false) => {
                let msg = format!(
                    "cannot assign through `{}`: it is a shared borrow `{}`",
                    s.val,
                    ty.name()
                );
                let fix = mutable_borrow_fix(cx, &s.val, elem);
                self.emit("E0406", msg, s.span, cx.path_str(), fix);
            }
            _ => {}
        }
        if let Some(v) = value {
            if v != elem.ty() {
                self.mismatch(cx, s, 1, elem.ty(), v, "assigned element");
            }
        }
    }

    /// Argument `i` of a call whose parameter is a borrow `want`.
    pub(crate) fn borrow_arg(&mut self, call: &Node, i: usize, want: Ty, cx: &mut FnCx<'_>) {
        let Ty::Slice(want_elem, want_mut) = want else {
            return;
        };
        let arg = &call.kids[i];
        let path = cx.child_path(&child_label(call.kind, i));
        let what = format!("argument {} of `{}`", i + 1, call.val);
        let spelled = |m: bool, name: &str| format!("&{}{name}", if m { "mut " } else { "" });
        if arg.kind != Kind::Ref {
            let Some(got) = self.sub(call, i, cx) else {
                return;
            };
            if got != want {
                let fix = (arg.kind == Kind::Var && got.element().is_some()).then(|| Fix {
                    description: format!("borrow it: `{}`", spelled(want_mut, &arg.val)),
                    patch: vec![PatchOp::replace(
                        path.clone(),
                        arg.hash(),
                        spelled(want_mut, &arg.val),
                    )],
                });
                let msg = format!("{what}: expected `{}`, found `{}`", want.name(), got.name());
                self.emit("E0201", msg, arg.span, path, fix);
            }
            return;
        }
        let target = &arg.kids[0];
        if target.val.contains('.') {
            let msg = format!(
                "cannot borrow `{}`: fields are scalars, text or structs; arrays cannot live inside structs",
                target.val
            );
            self.emit("E0515", msg, arg.span, path, None);
            return;
        }
        let borrows_mut = arg.val == "&mut";
        if borrows_mut != want_mut {
            let msg = format!(
                "{what}: expected `{}`, found `{}`",
                want.name(),
                spelled(borrows_mut, &target.val)
            );
            let fix = Fix {
                description: format!("write `{}`", spelled(want_mut, &target.val)),
                patch: vec![PatchOp::replace(
                    path.clone(),
                    arg.hash(),
                    spelled(want_mut, &target.val),
                )],
            };
            self.emit("E0405", msg, arg.span, path.clone(), Some(fix));
        }
        let Some(info) = cx
            .lookup(&target.val)
            .map(|v| (v.ty, v.mutable, v.decl.clone()))
        else {
            self.unknown_variable(cx, arg, target, path);
            return;
        };
        let (Some(ty), mutable, decl) = info else {
            return;
        };
        let Some(elem) = ty.element() else {
            let msg = format!(
                "cannot borrow `{}`: it is `{}`, not an array",
                target.val,
                ty.name()
            );
            self.emit("E0407", msg, arg.span, path, None);
            return;
        };
        if elem != want_elem {
            let msg = format!(
                "{what}: expected `{}`, found `{}`",
                want.name(),
                Ty::Slice(elem, borrows_mut).name()
            );
            self.emit("E0201", msg, arg.span, path.clone(), None);
        }
        if !borrows_mut {
            return;
        }
        match ty {
            Ty::Arr(..) if !mutable => {
                let fix = decl.as_deref().and_then(|d| make_mutable_fix(cx.f, d));
                let msg = format!(
                    "cannot borrow `{}` as mutable: it was not declared with `let mut`",
                    target.val
                );
                self.emit("E0203", msg, arg.span, path, fix);
            }
            Ty::Slice(_, false) => {
                let msg = format!(
                    "cannot borrow `{}` as mutable: it is a shared borrow `{}`",
                    target.val,
                    ty.name()
                );
                let fix = mutable_borrow_fix(cx, &target.val, elem);
                self.emit("E0406", msg, arg.span, path, fix);
            }
            _ => {}
        }
    }

    /// Argument `i` of a call whose parameter is `&string`: `&s` for a string
    /// `s`, or a `&string` parameter passed on as it is. A string is only ever
    /// borrowed for reading.
    pub(crate) fn borrow_str_arg(&mut self, call: &Node, i: usize, cx: &mut FnCx<'_>) {
        let arg = &call.kids[i];
        let path = cx.child_path(&child_label(call.kind, i));
        let what = format!("argument {} of `{}`", i + 1, call.val);
        if arg.kind != Kind::Ref {
            let Some(got) = self.sub(call, i, cx) else {
                return;
            };
            if got != Ty::StrRef {
                let fix = (arg.kind == Kind::Var && got == Ty::String).then(|| Fix {
                    description: format!("borrow it: `&{}`", arg.val),
                    patch: vec![PatchOp::replace(
                        path.clone(),
                        arg.hash(),
                        format!("&{}", arg.val),
                    )],
                });
                let msg = format!("{what}: expected `&string`, found `{}`", got.name());
                self.emit("E0201", msg, arg.span, path, fix);
            }
            return;
        }
        let target = &arg.kids[0];
        if target.val.contains('.') {
            let msg = format!(
                "cannot borrow `{}`: a string cannot live inside a struct",
                target.val
            );
            self.emit("E0515", msg, arg.span, path, None);
            return;
        }
        if arg.val == "&mut" {
            let msg = format!(
                "{what}: a string is only borrowed for reading; write `&{}`",
                target.val
            );
            let fix = Fix {
                description: format!("write `&{}`", target.val),
                patch: vec![PatchOp::replace(
                    path.clone(),
                    arg.hash(),
                    format!("&{}", target.val),
                )],
            };
            self.emit("E0405", msg, arg.span, path.clone(), Some(fix));
        }
        let Some(info) = cx.lookup(&target.val).map(|v| v.ty) else {
            self.unknown_variable(cx, arg, target, path);
            return;
        };
        if let Some(ty) = info {
            if !matches!(ty, Ty::String | Ty::StrRef) {
                let msg = format!(
                    "cannot borrow `{}`: it is `{}`, not a string",
                    target.val,
                    ty.name()
                );
                self.emit("E0407", msg, arg.span, path, None);
            }
        }
    }

    /// One call may not borrow the same variable twice when one of the borrows is `&mut`.
    pub(crate) fn check_double_borrows(&mut self, call: &Node, cx: &FnCx<'_>) {
        let borrows: Vec<(usize, &str, bool)> = call
            .kids
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == Kind::Ref)
            .map(|(i, a)| (i, a.kids[0].val.as_str(), a.val == "&mut"))
            .collect();
        for (j, &(i, name, is_mut)) in borrows.iter().enumerate() {
            if borrows[..j]
                .iter()
                .any(|&(_, other, other_mut)| other == name && (is_mut || other_mut))
            {
                let msg = format!(
                    "`{name}` is borrowed twice in one call and one of the borrows is `&mut`"
                );
                self.error_at_child(cx, call, i, "E0404", msg);
            }
        }
    }
}

/// Patch that turns the shared borrow parameter `name` into a `&mut [T]`.
fn mutable_borrow_fix(cx: &FnCx<'_>, name: &str, elem: Elem) -> Option<Fix> {
    let params = &cx.f.kids[0].kids;
    let at = params.iter().position(|p| p.val == name)?;
    let ty = &params[at].kids[0];
    Some(Fix {
        description: format!("declare `{name}` as `&mut [{}]`", elem.name()),
        patch: vec![PatchOp::replace(
            format!("{}/params/{at}/type", cx.f.val),
            ty.hash(),
            format!("&mut [{}]", elem.name()),
        )],
    })
}
