//! Expressions that name a place: a variable, a field, an element. Looking at a
//! place leaves its value there; using it as a value copies it, or moves it when
//! it owns something on the heap.

use crate::ast::{Kind, Node};
use crate::defs::RESERVED_PREFIX;
use crate::diag::Fix;
use crate::patch::PatchOp;
use crate::printer::print_snippet;
use crate::types::{Ty, ERROR, JSON_VALUE, SEALED_TYPES};

use super::context::{overlap, Cx, Held, Moved};
use super::conversions::becomes_error;
use super::{foreign, Checker};

/// Types that one type may be made of. Two of a kind in every level double it each time.
const MAX_TYPE_PARTS: usize = 1000;

/// Whether a place can be written to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Writable {
    Yes,
    /// The variable was not declared with `let mut`.
    Fixed,
    /// It is reached through a `&` borrow.
    Shared,
    Constant,
    /// It belongs to a value made on the spot.
    Temporary,
    /// It is shared with others, who only look at it.
    Behind,
    /// An end of a range, which goes with how many numbers there are.
    End,
}

/// Whether the value can be taken out of its place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Movable {
    /// A variable of this function, or a field of one.
    Yes,
    Borrowed,
    Element,
}

#[derive(Clone, Debug)]
pub(super) struct Spot {
    /// The variable the place is part of; `None` for a constant or a value made
    /// on the spot.
    pub(super) var: Option<usize>,
    /// The fields after the variable, up to the first index.
    pub(super) path: String,
    pub(super) writable: Writable,
    pub(super) movable: Movable,
}

/// An expression that was looked at.
#[derive(Debug, Clone)]
pub(super) struct Looked {
    pub(super) ty: Ty,
    /// `None` for a value made on the spot.
    pub(super) spot: Option<Spot>,
}

/// A part of a variable that one operand of an expression looks at.
pub(super) struct Operand {
    /// The child of the expression it is.
    at: usize,
    var: usize,
    path: String,
    ty: Ty,
    /// Where the part of the log starts that comes after it.
    mark: usize,
}

impl Looked {
    /// Whether it is a place that can be written to.
    pub(super) fn is_writable(&self) -> bool {
        let spot = self.spot.as_ref();
        spot.is_some_and(|s| s.writable == Writable::Yes)
    }

    pub(super) fn operand(&self, at: usize, cx: &Cx<'_>) -> Option<Operand> {
        let (var, path) = self.var_and_path()?;
        Some(Operand {
            at,
            var,
            path: path.to_string(),
            ty: self.ty,
            mark: cx.mark(),
        })
    }

    pub(super) fn made(ty: Ty) -> Looked {
        Looked { ty, spot: None }
    }

    /// The variable it is part of, and the fields up to it or to the element it is in.
    pub(super) fn var_and_path(&self) -> Option<(usize, &str)> {
        let spot = self.spot.as_ref()?;
        Some((spot.var?, &spot.path))
    }

    pub(super) fn var(&self) -> Option<usize> {
        self.spot.as_ref().and_then(|s| s.var)
    }
}

/// `clone(&place)`
fn cloned(place: &Node) -> Node {
    let borrow = match place.kind {
        Kind::Ref => place.clone(),
        _ => Node::new(Kind::Ref, "&", vec![place.clone()]),
    };
    Node::new(Kind::Call, "clone", vec![borrow])
}

impl<'s> Checker<'s> {
    /// Checks an expression as a value: a place is copied or moved from.
    pub(super) fn value<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        if !cx.parts.is_empty() && cx.parts.contains(&(std::ptr::from_ref(n) as usize)) {
            return self.part_at_end(n, want, cx);
        }
        let known = want.map(|t| cx.resolve(t));
        if let Some((inner, mutable)) = Self::lends_on(n, known) {
            return self.lent_on(n, Some(inner), mutable, cx);
        }
        let is_open = matches!(known, None | Some(Ty::Infer(_)));
        if is_open && self.passes_on(n, cx) {
            return self.lent_on(n, None, true, cx);
        }
        if is_open && self.is_seen_on(n, cx) {
            return self.lent_on(n, None, false, cx);
        }
        cx.giving = Some(n);
        let looked = self.look(n, want, cx)?;
        // What gives a place gives it on, unless the value there is called for.
        if let (Some(place @ Ty::Ref(..)), None | Some(Ty::Infer(_) | Ty::Ref(..))) =
            (n.ty.get(), known)
        {
            return Some(place);
        }
        if let Some(copy) = self.copied_out(n, &looked, cx) {
            return Some(copy);
        }
        // What an `error` is made of is only looked at.
        let is_error = want.map(|t| cx.resolve(t)) == Some(ERROR);
        if !(is_error && becomes_error(ERROR, cx.resolve(looked.ty))) {
            self.consume(n, &looked, cx);
        }
        Some(looked.ty)
    }

    /// Checks an expression without taking its value away, and notes its type.
    /// `want` is the type its place calls for, a hint that need not come true.
    pub(super) fn look<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Looked> {
        let since = cx.lent.len();
        let looked = match n.kind {
            Kind::Var => self.named(n, false, cx)?,
            Kind::Field | Kind::Index => self.place(n, cx)?,
            Kind::Unary if n.val == "*" => self.starred(n, cx)?,
            _ => Looked::made(self.compute(n, want, cx)?),
        };
        if looked.ty.is_larger_than(MAX_TYPE_PARTS)
            || cx.resolve(looked.ty).is_larger_than(MAX_TYPE_PARTS)
        {
            let msg = format!(
                "the type of this is made of more than {MAX_TYPE_PARTS} types; declare a type without parameters for part of it"
            );
            self.error(cx, "E0409", n, msg, None);
            return None;
        }
        cx.note(n, looked.ty);
        if let (Ty::Ref(inner, mutable), None) = (cx.resolve(looked.ty), &looked.spot) {
            let mutable = mutable && !self.is_lead(n);
            return Some(Self::as_place(*inner, mutable, since, cx));
        }
        if let Some((var, path)) = looked.var_and_path() {
            cx.note_look(var, path);
        }
        Some(self.as_wanted(n, looked, want, cx))
    }

    /// Takes the value of a place that was looked at: a copy, or the value
    /// itself, which then is no longer there.
    pub(super) fn consume<'a>(&mut self, n: &'a Node, looked: &Looked, cx: &mut Cx<'a>) {
        self.take(n, looked, None, cx);
    }

    /// Like `consume`, for a loop or an arm that takes the value apart.
    pub(super) fn take<'a>(
        &mut self,
        n: &'a Node,
        looked: &Looked,
        taker: Option<usize>,
        cx: &mut Cx<'a>,
    ) {
        let ty = cx.resolve(looked.ty);
        let is_lent = std::mem::take(&mut cx.lends);
        let Some(spot) = &looked.spot else {
            return;
        };
        if !is_lent && spot.var.is_some_and(|v| cx.closures.contains(&v)) {
            let msg = format!(
                "`{}` uses variables from around it, so it can only be called, or handed to a function that does not keep it",
                n.val
            );
            self.error(cx, "E0408", n, msg, None);
            return;
        }
        if let Ty::Arr(..) | Ty::Slice(..) = ty {
            let msg =
                "arrays are not copied; pass `&name` to borrow it, or keep the values in a `vec`"
                    .to_string();
            let copy = "copy it with `clone`".to_string();
            let fix = self.swap(cx, n, &cloned(n), copy);
            self.error(cx, "E0402", n, msg, Some(fix));
            return;
        }
        if !self.sigs.is_owned(ty) {
            return;
        }
        if spot.writable == Writable::Constant && spot.movable == Movable::Borrowed {
            // Every use of a constant is a value of its own, like a literal.
            return;
        }
        let of = n
            .target
            .get()
            .filter(|_| spot.var.is_none() && n.kind == Kind::Var);
        if let Some(Ty::Named(full, _)) = of {
            // So it is for one that a function works out, if there can be a copy.
            let is_static = self.sigs.function(full).is_some_and(|f| f.is_static);
            if is_static && self.sigs.without_copy(ty).is_none() {
                return;
            }
        }
        if spot.movable != Movable::Yes {
            let why = match spot.movable {
                Movable::Element => "an element stays in its container",
                _ => "it is borrowed",
            };
            let msg = format!(
                "cannot take a `{}` out of here: {why}; copy it with `clone`, or borrow it",
                ty.name()
            );
            let mut fix = self.swap(cx, n, &cloned(n), "copy it with `clone`".to_string());
            // `let b = a;` for a `&` or a `&mut` is another name for the same place, and no copy.
            let is_let = matches!(cx.path.last(), Some((Kind::Let, 1)));
            let of = spot.var.and_then(|v| cx.vars[v].ty);
            if let (true, true, Some(Ty::Ref(_, mutable))) = (is_let, spot.path.is_empty(), of) {
                let how = if mutable { "&mut" } else { "&" };
                let lent = Node::new(Kind::Ref, how, vec![n.clone()]);
                fix = self.swap(cx, n, &lent, format!("borrow it on with `{how}`"));
            }
            self.error_if_owned(ty, "E0604", n, (cx.path_str(), msg), Some(fix), cx);
            return;
        }
        let Some(var) = spot.var else {
            return;
        };
        self.may_write(var, &spot.path, "moved", n, cx);
        cx.note_write(var, &spot.path, taker);
        cx.note_moved(Moved {
            var,
            path: spot.path.clone(),
            by: n,
            taker,
            ty,
        });
    }

    /// Reports an error that is one only if `ty` owns something. What is not known yet is
    /// looked at again at the end of the function.
    fn error_if_owned(
        &mut self,
        ty: Ty,
        code: &str,
        n: &Node,
        (path, msg): (String, String),
        fix: Option<Fix>,
        cx: &mut Cx<'_>,
    ) {
        if ty.is_open() {
            let doubt = super::make_diag(self.project, code, msg, n.span, path, fix);
            cx.doubts.push((ty, doubt));
        } else {
            self.emit(code, msg, n.span, path, fix);
        }
    }

    /// Reports a change to a variable that a loop or a match around it looks into.
    pub(super) fn may_write(
        &mut self,
        var: usize,
        path: &str,
        what: &str,
        n: &Node,
        cx: &mut Cx<'_>,
    ) {
        if let Some(h) = cx.holder(var, path) {
            // That it is in use may have been said already.
            let here = cx.path_str();
            if (self.diags.last()).is_some_and(|d| d.code == "E0404" && d.node == here) {
                return;
            }
            let msg = format!(
                "`{}` cannot be {what} here: {} looks into it",
                cx.vars[var].name, h.by
            );
            let copy = "hand over a copy".to_string();
            let fix = (what == "moved").then(|| self.swap(cx, n, &cloned(n), copy));
            self.error(cx, "E0404", n, msg, fix);
        }
        cx.note_change(var, path);
    }

    /// What a name stands for: a variable or a part of one, a constant, a variant
    /// or a function. `assigning` allows a variable whose value was moved away.
    pub(super) fn named<'a>(
        &mut self,
        n: &'a Node,
        assigning: bool,
        cx: &mut Cx<'a>,
    ) -> Option<Looked> {
        let (root, fields) = match n.val.split_once('.') {
            Some((root, fields)) => (root, fields),
            None => (n.val.as_str(), ""),
        };
        let Some(var) = cx.lookup(root) else {
            return self.not_a_variable(n, root, fields, cx);
        };
        let info = &cx.vars[var];
        let declared = cx.resolve(info.ty?);
        let (writable, movable) = match declared {
            Ty::Ref(_, true) | Ty::Slice(_, true) => (Writable::Yes, Movable::Borrowed),
            Ty::Ref(..) | Ty::Slice(..) => (Writable::Shared, Movable::Borrowed),
            _ if info.mutable => (Writable::Yes, Movable::Yes),
            _ => (Writable::Fixed, Movable::Yes),
        };
        // A lambda can run more than once, so what is around it stays there.
        let movable = match var < cx.outside {
            true => Movable::Borrowed,
            false => movable,
        };
        let ty = self.fields(n, root, declared.target(), fields, cx)?;
        let (writable, movable) = match self.passed.take() {
            Some(writable) => (writable, Movable::Borrowed),
            None => (writable, movable),
        };
        if !assigning {
            self.still_there(n, var, fields, cx);
            cx.note_use(var, fields);
        }
        Some(Looked {
            ty,
            spot: Some(Spot {
                var: Some(var),
                path: fields.to_string(),
                writable,
                movable,
            }),
        })
    }

    /// Reports the use of a value that was moved away.
    pub(super) fn still_there<'a>(&mut self, n: &Node, var: usize, path: &str, cx: &mut Cx<'a>) {
        let changes = |h: &&Held<'a>| h.mutable && cx.looks_into(h, var, path) && cx.is_needed(h);
        if let Some(h) = cx.held.iter().find(changes) {
            let msg = format!(
                "`{}` cannot be used here: {} can change it",
                cx.vars[var].name, h.by
            );
            self.error(cx, "E0404", n, msg, None);
            return;
        }
        let m = loop {
            let gone = |m: &&Moved<'_>| {
                m.var == var
                    && overlap(&m.path, path)
                    && cx.is_away(m)
                    && self.sigs.is_owned(cx.resolve(m.ty))
            };
            let Some(m) = cx.flow.moved.iter().find(gone).cloned() else {
                return;
            };
            // An arm that gives back the very value it takes apart needs a copy.
            let gives = cx.giving.is_some_and(|g| std::ptr::eq(g, n));
            if gives && cx.is_inside(m.taker) || !cx.look_instead(m.taker) {
                break m;
            }
        };
        // Said once, it need not be said for every later use.
        cx.flow.moved.retain(|x| x.var != var);
        let name = cx.vars[var].name;
        let whole = part_name(name, &m.path);
        let msg = match m.taker {
            None if crate::ast::is_unset(m.by) => {
                format!("`{whole}` has no value yet; give it one on every way that leads here")
            }
            Some(_) => format!(
                "a loop or a `match` before this took `{whole}` apart and moved what it found on; let it work on `clone(&{whole})`, or clone what it keeps"
            ),
            None => format!(
                "`{whole}` was moved away before this; a value has one owner, so pass `&{whole}` to lend it or `clone(&{whole})` to hand over a copy"
            ),
        };
        let fix = clone_where_moved(cx, &m, &whole).filter(|_| !crate::ast::is_unset(m.by));
        let ty = cx.resolve(m.ty);
        self.error_if_owned(ty, "E0602", n, (cx.path_str(), msg), fix, cx);
    }

    /// Reports what a round of a loop moves away although the next one needs it.
    pub(super) fn moved_in_loop(&mut self, m: &Moved<'_>, cx: &mut Cx<'_>) {
        let whole = part_name(cx.vars[m.var].name, &m.path);
        let msg = format!(
            "`{whole}` is moved away here, and the next round of the loop needs it again; pass `&{whole}` to lend it or `clone(&{whole})` to hand over a copy"
        );
        let fix = clone_where_moved(cx, m, &whole);
        let path = cx.path_of(m.by).unwrap_or_default();
        let ty = cx.resolve(m.ty);
        self.error_if_owned(ty, "E0605", m.by, (path, msg), fix, cx);
    }

    /// A name that is no variable.
    fn not_a_variable<'a>(
        &mut self,
        n: &'a Node,
        root: &str,
        fields: &str,
        cx: &mut Cx<'a>,
    ) -> Option<Looked> {
        if n.val == crate::ast::NOTHING {
            return Some(Looked::made(Ty::Unit));
        }
        let hidden = root.starts_with(RESERVED_PREFIX) && !self.sigs.runtime;
        if let Some(ty) = self.const_of_param(n, root, cx) {
            return Some(Looked::made(ty));
        }
        if let Some(ty) = self.number_param(n, cx) {
            return Some(Looked::made(ty));
        }
        let (bare, written) = crate::defs::without_types(root);
        if let Some((full, c)) = self.sigs.find_constant(bare, cx.module) {
            let ty = self.fields(n, root, c.ty, fields, cx)?;
            cx.note_target(n, &full, &[]);
            return Some(Looked {
                ty,
                spot: Some(Spot {
                    var: None,
                    path: String::new(),
                    writable: Writable::Constant,
                    movable: Movable::Borrowed,
                }),
            });
        }
        if let Some((full, sig)) = self
            .sigs
            .find_function(bare, cx.module)
            .filter(|f| f.1.is_static)
        {
            // `Fixed::ONE::<8>`: each type has one of its own.
            let args: Vec<Ty> = sig.generics.iter().map(|_| cx.fresh()).collect();
            if let Some(text) = written {
                let types = self.written_types(n, text, cx);
                if !self.take_types(n, bare, &types, &args, cx) {
                    return None;
                }
            }
            for (at, of) in &sig.bounds {
                self.promise(args[*at], of.subst(&sig.generics, &args), n, cx);
            }
            let ret = self.sigs.filled(sig.ret, &sig.generics, &args);
            let ty = self.fields(n, root, ret, fields, cx)?;
            // What holds a lock on the way to the field can change it.
            let writable = self.passed.take().unwrap_or(Writable::Behind);
            for effect in &sig.effects {
                self.need_effect(cx, n, root, effect);
            }
            cx.note_target(n, &full, &args);
            return Some(Looked {
                ty,
                spot: Some(Spot {
                    var: None,
                    path: String::new(),
                    writable,
                    movable: Movable::Borrowed,
                }),
            });
        }
        if fields.is_empty() && !hidden {
            // `Shape::area` can be a function of the type as well.
            if self.sigs.find_function(&n.val, cx.module).is_none() {
                if let Some(ty) = self.variant_value(n, cx) {
                    return ty.map(Looked::made);
                }
            }
            if let Some(ty) = self.function_value(n, cx) {
                return ty.map(Looked::made);
            }
        }
        if let Some(better) = foreign::variable(&n.val) {
            let text = print_snippet(&better);
            let fix = self.swap(cx, n, &better, format!("write `{text}`"));
            self.error(
                cx,
                "E0101",
                n,
                format!("unknown variable `{root}`"),
                Some(fix),
            );
            return None;
        }
        let mut names: Vec<&str> = cx.names().collect();
        names.extend(self.sigs.constant_names(cx.module));
        let variants = self.sigs.variant_names(cx.module);
        names.extend(variants.iter().map(String::as_str));
        let fix = self.did_you_mean(cx, n, root, names.into_iter(), |best| {
            format!("{best}{}", &n.val[root.len()..])
        });
        let source = &self.project.files[n.span.file as usize].text;
        let in_text = source.as_bytes().get(n.span.start as usize) == Some(&b'"');
        let hint = match &fix {
            _ if in_text => {
                format!("; `{{{root}}}` in a string is its value, `\\{{{root}}}` the text itself")
            }
            None => self.no_module(root),
            Some(_) => String::new(),
        };
        let msg = format!("unknown variable `{root}`{hint}");
        self.error(cx, "E0101", n, msg, fix);
        None
    }

    /// Follows a path of fields from a value of type `ty`. `before` is what the
    /// path belongs to, for messages.
    pub(super) fn fields(
        &mut self,
        n: &Node,
        before: &str,
        ty: Ty,
        path: &str,
        cx: &mut Cx<'_>,
    ) -> Option<Ty> {
        let mut ty = ty;
        if path.is_empty() {
            return Some(ty);
        }
        let mut prefix = before.to_string();
        for (i, field) in path.split('.').enumerate() {
            ty = cx.resolve(ty);
            while let Some((inner, can_change)) = ty.behind() {
                self.passed = Some(match can_change {
                    true => Writable::Yes,
                    false => Writable::Behind,
                });
                ty = cx.resolve(inner);
            }
            if let (Some((def, at)), Ty::Named(_, args)) = (self.sigs.numbered(ty, field), ty) {
                ty = self
                    .sigs
                    .filled(def.members[0].slots[at].ty, &def.generics, args);
                prefix.push('.');
                prefix.push_str(field);
                continue;
            }
            if let (Ty::Named("range", [kind]), "start" | "end") = (ty, field) {
                self.passed = Some(Writable::End);
                ty = *kind;
                prefix.push('.');
                prefix.push_str(field);
                continue;
            }
            let def = match ty {
                // How a map is made up is for the library alone.
                Ty::Named(name, _) if SEALED_TYPES.contains(&name) && !self.sigs.runtime => None,
                Ty::Named(name, _) => self.sigs.type_def(name).filter(|d| !d.is_enum),
                _ => None,
            };
            let has_it = def.is_some_and(|d| d.position(field).is_some());
            if !has_it && self.led_field(n, ty, i, cx) {
                return None;
            }
            let (Some(def), Ty::Named(name, args)) = (def, ty) else {
                self.no_fields(n, &prefix, ty, field, cx);
                return None;
            };
            let Some(at) = def.position(field) else {
                let names: Vec<&str> = def.names().collect();
                let list = names.join(", ");
                let fix = self.member_you_mean(cx, n, (field, name), names.into_iter(), |best| {
                    let mut parts: Vec<&str> = path.split('.').collect();
                    parts[i] = best;
                    let head = &n.val[..n.val.len() - path.len()];
                    format!("{head}{}", parts.join("."))
                });
                let msg = match ty.tuple_parts() {
                    Some(parts) => format!(
                        "a `{}` has no `.{field}`; its values are `.0` to `.{}`",
                        ty.name(),
                        parts.len() - 1
                    ),
                    None => {
                        format!("struct `{name}` has no field `{field}`; its fields are {list}")
                    }
                };
                let fix = fix.filter(|_| ty.tuple_parts().is_none());
                self.error(cx, "E0512", n, msg, fix);
                return None;
            };
            ty = self
                .sigs
                .filled(def.members[at].slots[0].ty, &def.generics, args);
            prefix.push('.');
            prefix.push_str(field);
        }
        Some(ty)
    }

    fn no_fields(&mut self, n: &Node, prefix: &str, ty: Ty, field: &str, cx: &Cx<'_>) {
        if let Ty::Infer(_) = ty {
            let msg = format!(
                "the type of `{prefix}` is not known here, so neither is its `{field}`; write it where the variable is made, as in `let mut m: map<string, (i64, i64)> = new_map();`"
            );
            self.error(cx, "E0513", n, msg, None);
            return;
        }
        let hint = match ty {
            Ty::Named("map", _) => {
                "not a struct; there are `m[key]`, `get`, `keys(m)`, `values(m)` and `len(m)`"
            }
            Ty::Named(name, _) if SEALED_TYPES.contains(&name) => "not a struct",
            Ty::Named(name, _) if self.sigs.type_def(name).is_some() => {
                "an enum, look inside with `match`"
            }
            _ if matches!(field, "len" | "length" | "size") => {
                "not a struct; its length is `len(..)`"
            }
            _ => "not a struct",
        };
        let msg = format!(
            "cannot read field `{field}` of `{prefix}`: it is `{}`, {hint}",
            ty.name()
        );
        self.error(cx, "E0513", n, msg, None);
    }

    /// `base.field` and `base[index]`.
    fn place<'a>(&mut self, n: &'a Node, cx: &mut Cx<'a>) -> Option<Looked> {
        let base = self.child(n, 0, cx, |c, b, cx| c.look(b, None, cx));
        if n.kind == Kind::Field {
            let base = base?;
            let ty = self.fields(n, "this value", base.ty, &n.val, cx)?;
            let spot = match self.passed.take() {
                Some(writable) => Some(Spot {
                    writable,
                    movable: Movable::Borrowed,
                    ..base.spot.unwrap_or(Spot {
                        var: None,
                        path: String::new(),
                        writable,
                        movable: Movable::Borrowed,
                    })
                }),
                None => base.spot,
            };
            return Some(Looked { ty, spot });
        }
        let base = base.map(|b| self.through(&n.kids[0], b, cx));
        if let Some(found) = base.as_ref().and_then(|b| self.own_element(n, b, cx)) {
            return found;
        }
        let mark = cx.mark();
        let container = base.as_ref().map(|b| cx.resolve(b.ty));
        if n.kids[1].kind == Kind::Range {
            let position = cx.position();
            self.child(n, 1, cx, |c, r, cx| c.ends(r, position, cx));
            self.index_kept(n, base.as_ref(), mark, cx);
            let container = container?;
            if let Some(e) = container.element().filter(|_| is_lent_part(n)) {
                return Some(element(base?, Ty::Slice(e.leak(), true)));
            }
            return match (container, container.element()) {
                (Ty::String, _) => Some(Looked::made(Ty::String)),
                (_, Some(e)) => Some(Looked::made(Ty::Vec(e.leak()))),
                _ if self.led_element(n, container, cx) => None,
                _ => {
                    let msg = format!("there is no part of a `{}`", container.name());
                    self.error(cx, "E0407", n, msg, None);
                    None
                }
            };
        }
        if let Some(Ty::Named("map" | "BTreeMap", [key, value])) = container {
            self.child(n, 1, cx, |c, k, cx| c.key(k, *key, cx));
            self.index_kept(n, base.as_ref(), mark, cx);
            return Some(element(base?, *value));
        }
        if let Some(json @ Ty::Named(JSON_VALUE, _)) = container {
            self.child(n, 1, cx, |c, k, cx| c.json_index(k, cx));
            self.index_kept(n, base.as_ref(), mark, cx);
            return Some(element(base?, json));
        }
        let position = cx.position();
        self.child(n, 1, cx, |c, i, cx| {
            let got = c.value(i, Some(position), cx)?;
            if cx.resolve(got).is_range() {
                let msg = "which part is meant is written with its ends: `list[r.start..r.end]`, and `list[*r.start()..=*r.end()]` for a range that was made with `..=`";
                c.error(cx, "E0201", i, msg.to_string(), None);
            } else if !c.goes_into(i, position, got, cx) {
                c.mismatch(cx, i, position, got, "index");
            }
            Some(got)
        });
        self.index_kept(n, base.as_ref(), mark, cx);
        let (base, container) = (base?, container?);
        let container = match container {
            Ty::Named("deque", [t]) => Ty::Vec(t),
            other => other,
        };
        match container {
            // A byte of a string is a plain number, not a place.
            Ty::String => Some(Looked::made(Ty::I64)),
            _ => match container.element() {
                Some(e) => Some(element(base, e)),
                None => {
                    if self.led_element(n, container, cx) {
                        return None;
                    }
                    let msg = format!("cannot index a value of type `{}`", container.name());
                    self.error(cx, "E0407", n, msg, None);
                    None
                }
            },
        }
    }

    /// The key of a map, which is only looked at.
    fn key<'a>(&mut self, k: &'a Node, key: Ty, cx: &mut Cx<'a>) {
        let key = cx.resolve(key);
        if let Some(got) = self.look(k, Some(key), cx) {
            if !cx.takes(k, key, got.ty) {
                self.mismatch(cx, k, key, got.ty, "key");
            }
        }
    }

    /// The index may not change what it indexes.
    fn index_kept(&mut self, n: &Node, base: Option<&Looked>, mark: usize, cx: &mut Cx<'_>) {
        let Some((var, path)) = base.and_then(Looked::var_and_path) else {
            return;
        };
        if cx.was_changed(mark..cx.mark(), var, path) {
            let msg = format!(
                "the index changes `{}` while it is being indexed; work the index out first",
                cx.vars[var].name
            );
            self.error(cx, "E0404", n, msg, None);
        }
    }

    /// What was looked at must still be there, and be the same, when it is read
    /// after the operands that follow it. `mark` is where the log about those starts.
    pub(super) fn undisturbed(&mut self, n: &Node, operands: &[Operand], cx: &mut Cx<'_>) {
        for o in operands {
            let ty = cx.resolve(o.ty);
            // Everything else is copied right away.
            if !self.sigs.is_owned(ty) && !matches!(ty, Ty::Arr(..) | Ty::Slice(..)) {
                continue;
            }
            if cx.was_changed(o.mark..cx.mark(), o.var, &o.path) {
                let msg = format!(
                    "`{}` is read here, but what follows in the same expression changes or takes it; work that out first",
                    cx.vars[o.var].name
                );
                let operand = &n.kids[o.at];
                cx.path.push((n.kind, o.at));
                let fix = self.swap(cx, operand, &cloned(operand), "copy it first".to_string());
                self.error(cx, "E0404", operand, msg, Some(fix));
                cx.path.pop();
                return;
            }
        }
    }

    /// Checks an expression as a value of exactly the type `want`.
    pub(super) fn expect<'a>(
        &mut self,
        n: &'a Node,
        want: Ty,
        what: &str,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let got = self.value(n, Some(want), cx)?;
        if !self.goes_into(n, want, got, cx) {
            self.mismatch(cx, n, want, got, what);
        }
        Some(got)
    }

    // ---- assignment -------------------------------------------------------

    /// Reports that a place cannot be written to; true when it can.
    pub(super) fn writable(&mut self, n: &Node, spot: Option<&Spot>, cx: &Cx<'_>) -> bool {
        self.freshen(n);
        let Some(spot) = spot else {
            let msg = "this value is made on the spot; there is nothing to change".to_string();
            self.error(cx, "E0203", n, msg, None);
            return false;
        };
        let name = spot.var.map_or("", |v| cx.vars[v].name);
        match spot.writable {
            Writable::Yes => true,
            // What `deref` gives is only looked at by whoever calls it.
            Writable::Shared if Self::is_in_lead(cx) => true,
            Writable::Fixed => {
                let from = |v: usize| cx.vars[v].lender.or_else(|| cx.taken_from(v));
                if let Some(lender) = spot.var.and_then(from) {
                    self.only_looks(n, name, lender, cx);
                    return false;
                }
                let decl = spot.var.and_then(|v| cx.vars[v].decl);
                if let Some(lender) = decl.and_then(|d| Self::seen_in(d, cx)) {
                    self.only_looks(n, name, lender, cx);
                    return false;
                }
                let param = spot.var.and_then(|v| Self::make_param_mutable(cx.f, v));
                let is_param = param.is_some();
                let from = decl.and_then(|d| Self::copied_place(d, cx));
                let fix = self.make_mutable(cx, decl, name).or(param);
                if let Some(from) = from {
                    let msg = format!(
                        "`{name}` is a copy of what `{from}` stands for, so a change of it would be lost; to change it there write `let {name}: &mut _ = ..`"
                    );
                    self.error(cx, "E0203", n, msg, None);
                    return false;
                }
                let msg = if is_param {
                    format!(
                        "cannot change `{name}`: the parameter was not declared as `mut {name}`"
                    )
                } else if decl.is_some() {
                    format!("cannot change `{name}`: it was not declared with `let mut`")
                } else {
                    format!("cannot change `{name}`; copy it into a `let mut` variable first")
                };
                self.error(cx, "E0203", n, msg, fix);
                false
            }
            Writable::Shared => {
                let decl = spot.var.and_then(|v| cx.vars[v].decl);
                let seen = decl.and_then(|d| Self::seen_in(d, cx));
                if let Some(lender) = spot.var.and_then(|v| cx.vars[v].lender).or(seen) {
                    self.only_looks(n, name, lender, cx);
                    return false;
                }
                let fix = spot.var.and_then(|v| lend_mutably(cx.f, v));
                let how = match &fix {
                    Some(_) => "it is borrowed with `&`; the parameter has to be a `&mut`",
                    None => "it is only looked at; change a copy, made with `clone`",
                };
                let msg = format!("cannot change `{name}`: {how}");
                self.error(cx, "E0406", n, msg, fix);
                false
            }
            Writable::Constant => {
                let msg = "a constant cannot change".to_string();
                self.error(cx, "E0203", n, msg, None);
                false
            }
            Writable::Temporary if is_in_copy(n) => {
                let msg = "a part of a list is a copy here, so a change of it would be lost; give the part a name first: `let part = &mut list[a..b];`";
                self.error(cx, "E0203", n, msg.to_string(), None);
                false
            }
            Writable::Temporary => true,
            Writable::Behind => {
                let msg = "what is shared can only be looked at, and so can what is locked with `read`; keep what changes in a `Mutex`, or change a copy, made with `clone`";
                self.error(cx, "E0406", n, msg.to_string(), None);
                false
            }
            Writable::End => {
                let msg = "a range stays as it is; make another one: `r = r.start..end;`";
                self.error(cx, "E0203", n, msg.to_string(), None);
                false
            }
        }
    }

    /// Notes in the elements of maps on the way to something that changes that a missing one
    /// is added first.
    pub(super) fn freshen(&self, n: &Node) {
        match n.kind {
            Kind::Ref | Kind::Field => self.freshen(&n.kids[0]),
            Kind::Index => {
                if let Some(Ty::Named("map" | "BTreeMap" | JSON_VALUE, _)) =
                    n.kids[0].ty.get().map(Ty::target)
                {
                    n.target.set(Ty::named(FRESH));
                }
                self.freshen(&n.kids[0]);
            }
            Kind::AssignIndex => self.freshen(&n.kids[0]),
            _ => {}
        }
    }

    /// Reports a change of something that a `match` or a loop only looks at.
    fn only_looks(&mut self, n: &Node, name: &str, lender: &Node, cx: &Cx<'_>) {
        let place = match lender.kind {
            Kind::Ref => &lender.kids[0],
            _ => lender,
        };
        let lent = Node::new(Kind::Ref, "&mut", vec![place.clone()]);
        let text = print_snippet(&lent);
        let msg = format!("cannot change `{name}` here; to change it in place write `{text}`");
        let fix = cx.path_of(lender).map(|path| {
            let what = format!("write `{text}`");
            Fix::new(what, PatchOp::replace(path, lender.hash(), text))
        });
        self.error(cx, "E0406", n, msg, fix);
    }

    /// `name = value;`, where the name may be a path of fields.
    pub(super) fn assign<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        if let Some(var) = cx.lookup(&s.val).filter(|v| cx.cursors.contains(v)) {
            self.point_elsewhere(s, var, cx);
            return;
        }
        // `x += value` for a type that says what that does.
        let value = &s.kids[0];
        let adds = value.kind == Kind::Binary && value.kids[0].kind == Kind::Var;
        if adds && value.kids[0].val == s.val {
            let root = s.val.split('.').next().and_then(|root| cx.lookup(root));
            let ty = root.and_then(|v| cx.vars[v].ty).map(|t| cx.resolve(t));
            let ty = match (ty.map(Ty::target), s.val.split_once('.')) {
                (Some(ty), Some((root, path))) => self.fields(s, root, ty, path, cx),
                (ty, _) => ty,
            };
            let calls = ty.is_some_and(|ty| {
                self.child(s, 0, cx, |c, v, cx| c.own_assignment(v, ty, None, cx))
            });
            if calls {
                cx.note(s, Ty::Unit);
                return;
            }
        }
        self.assign_to(s, s, 0, cx);
    }

    /// The same for the name in `name`, with the value in the child `at` of the statement.
    fn assign_to<'a>(&mut self, s: &'a Node, name: &'a Node, at: usize, cx: &mut Cx<'a>) {
        let target = self.named(name, true, cx);
        if let Some(target) = (target.as_ref()).filter(|t| cx.resolve(t.ty).behind().is_some()) {
            return self.assign_handle(s, at, target, cx);
        }
        let want = target.as_ref().map(|t| cx.resolve(t.ty));
        if matches!(want, Some(Ty::Arr(..) | Ty::Slice(..))) {
            let msg = match want {
                Some(Ty::Slice(_, true)) => format!(
                    "`{}` is one part of a list and cannot come to stand for another; go through it with an index, or hand the rest on as `&mut {0}[a..b]` to a function",
                    name.val
                ),
                _ => format!(
                    "cannot assign a whole array to `{}`; assign its elements one by one",
                    name.val
                ),
            };
            self.error(cx, "E0402", s, msg, None);
            return;
        }
        let since = cx.lent.len();
        let before = cx.mark();
        let got = self.child(s, at, cx, |c, v, cx| {
            // `best = &x;` for something that is copied.
            let is_seen = v.kind == Kind::Ref && v.val == "&";
            let is_copied = want.is_some_and(|t| !c.sigs.is_owned(t));
            let got = match is_seen && is_copied {
                true => c.peel(v, want, cx)?.ty,
                false => c.value(v, want, cx)?,
            };
            if let Some(want) = want {
                // The type of a field is written, that of a variable need not be.
                if name.val.contains('.') {
                    cx.goes_where_written(want, got);
                }
                if !c.goes_into(v, want, got, cx) {
                    c.mismatch(cx, v, want, got, "assigned value");
                }
            }
            Some(got)
        });
        let Some(target) = target else {
            return;
        };
        if std::ptr::eq(s, name) {
            self.read_before_changed(s, &target, before..cx.mark(), cx);
        }
        if let Some(var) = target
            .var()
            .filter(|_| super::lending::has_place(target.ty))
        {
            self.stays_within(s, var, since, cx);
        }
        if got == Some(Ty::Unit) {
            let msg = "this value holds nothing that could be assigned".to_string();
            self.error(cx, "E0207", s, msg, None);
        }
        cx.note(name, target.ty);
        self.renew(s, &target, cx);
    }

    /// Notes that a variable, or a field of one, gets a new value.
    pub(super) fn renew<'a>(&mut self, s: &'a Node, target: &Looked, cx: &mut Cx<'a>) {
        let spot = target.spot.as_ref();
        if !self.writable(s, spot, cx) {
            return;
        }
        if cx.is_lent_object(target) {
            self.no_other_object(s, cx);
            return;
        }
        let Some((var, path)) = spot.and_then(|s| Some((s.var?, s.path.as_str()))) else {
            return;
        };
        if var < cx.outside {
            // What a lambda changes is lent to it, so there has to be something.
            self.still_there(s, var, path, cx);
        }
        self.may_write(var, path, "changed", s, cx);
        cx.note_write(var, path, None);
        // The variable has a value again; a field of something moved away has none.
        let inside = |m: &Moved<'_>| m.var == var && (path.is_empty() || m.path == path);
        cx.flow.moved.retain(|m| !inside(m));
        if path.is_empty() {
            cx.note_renewed(var);
        } else {
            cx.note_use(var, path);
            let gone = |m: &Moved<'_>| {
                m.var == var && overlap(&m.path, path) && m.path.len() < path.len() && cx.is_away(m)
            };
            if cx.flow.moved.iter().any(gone) {
                self.still_there(s, var, path, cx);
            }
            cx.flow
                .moved
                .retain(|m| m.var != var || !m.path.starts_with(&format!("{path}.")));
        }
    }

    /// `place[index] = value;`, `value.field = value;` and `place op= value;`
    pub(super) fn assign_place<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        if s.val.is_empty() && s.kids[0].kind == Kind::Var {
            self.assign_to(s, &s.kids[0], 1, cx);
            return;
        }
        let start = cx.mark();
        let target = self.child(s, 0, cx, |c, t, cx| c.look(t, None, cx));
        if let Some(looked) = target.clone().filter(|_| !s.val.is_empty()) {
            let ty = cx.resolve(looked.ty);
            if self.own_assignment(s, ty, Some(looked), cx) {
                return;
            }
        }
        let mark = cx.mark();
        let want = target.as_ref().map(|t| cx.resolve(t.ty));
        let got = self.child(s, 1, cx, |c, v, cx| {
            if s.val.is_empty() {
                let got = c.value(v, want, cx)?;
                if let Some(want) = want {
                    if !c.goes_into(v, want, got, cx) {
                        c.mismatch(cx, v, want, got, "assigned value");
                    }
                }
                return Some(got);
            }
            c.look(v, want.filter(|w| *w != Ty::String), cx)
                .map(|l| l.ty)
        });
        if s.val.is_empty() {
            self.places_kept(s, start..mark, cx);
        }
        let (Some(target), Some(got)) = (target, got) else {
            return;
        };
        if !s.val.is_empty() {
            let result = self.operand_types(s, &s.val, target.ty, got, 1, cx);
            let ty = cx.resolve(target.ty);
            if let Some(result) = result.filter(|r| *r != ty && !cx.unify(ty, *r)) {
                self.child(s, 1, cx, |c, v, cx| {
                    c.mismatch(cx, v, ty, result, "assigned value");
                });
            }
        }
        let changed_since = target
            .var_and_path()
            .filter(|(var, path)| !s.val.is_empty() && cx.was_changed(mark..cx.mark(), *var, path));
        self.change(&s.kids[0], s, &target, cx);
        // A number is worked out before its place is looked up, so that is no trouble for one.
        let ty = cx.resolve(target.ty);
        let is_number = ty.is_whole() || ty.has_point() || ty.is_wide() || ty == Ty::Bool;
        if let Some((var, _)) = changed_since.filter(|_| !is_number) {
            let msg = format!(
                "the value changes `{}`, which this adds to; work the value out first",
                cx.vars[var].name
            );
            self.error(cx, "E0404", s, msg, None);
        }
    }

    /// `x = x + f()` reads `x` before `f` runs, and `x += f()` after it. They are one statement
    /// here, the second one, so the first has to be written that way when `f` changes `x`.
    fn read_before_changed(
        &mut self,
        s: &Node,
        target: &Looked,
        marks: std::ops::Range<usize>,
        cx: &mut Cx<'_>,
    ) {
        let value = &s.kids[0];
        let adds = value.kind == Kind::Binary
            && matches!(value.kids.first(), Some(own) if own.kind == Kind::Var && own.val == s.val);
        let ty = cx.resolve(target.ty);
        let is_number = ty.is_whole() || ty.has_point() || ty.is_wide() || ty == Ty::Bool;
        let Some((var, path)) = target.var_and_path().filter(|_| adds && is_number) else {
            return;
        };
        let path = path.to_string();
        if !cx.was_changed(marks, var, &path) {
            return;
        }
        // Whether it was written with `=` alone says the text.
        let file = self.project.files.get(s.span.file as usize);
        let text = file.map_or("", |f| f.text.as_str());
        let rest = text.get(s.span.start as usize..).unwrap_or("");
        let after = rest.trim_start_matches(|c: char| c.is_alphanumeric() || "_.:".contains(c));
        let after = after.trim_start();
        if after.starts_with('=') && !after.starts_with("==") {
            let msg = format!(
                "`{0}` is read here before the rest of the value changes it; work that out first, or write `{0} {1}= ..`, which reads `{0}` afterwards",
                s.val, value.val
            );
            self.error(cx, "E0404", s, msg, None);
        }
    }

    /// The value of an assignment is worked out before the places it goes to, which have to
    /// find everything they name where it was. The places are what the log says about
    /// `marks`.
    pub(super) fn places_kept<'a>(
        &mut self,
        s: &'a Node,
        marks: std::ops::Range<usize>,
        cx: &mut Cx<'a>,
    ) {
        let end = marks.end;
        for seen in cx.logged(marks) {
            if cx.was_changed(end..cx.mark(), seen.var, &seen.path) {
                self.child(s, 0, cx, |c, t, cx| {
                    c.still_there(t, seen.var, &seen.path, cx)
                });
            }
        }
    }

    /// Notes that the element or the field `place` changes. `s` is the node to blame.
    pub(super) fn change<'a>(
        &mut self,
        place: &Node,
        s: &'a Node,
        target: &Looked,
        cx: &mut Cx<'a>,
    ) {
        if place.kind == Kind::Index && place.kids[1].kind == Kind::Range {
            let msg = "part of a list cannot be assigned; assign its elements".to_string();
            self.error(cx, "E0407", s, msg, None);
            return;
        }
        if super::is_own_element(place) && target.spot.is_none() {
            let msg = "this element is a copy; the type needs a function `index_mut` that gives the place itself, as `IndexMut` has it";
            self.error(cx, "E0407", s, msg.to_string(), None);
            return;
        }
        if place.kind == Kind::Index && target.spot.is_none() {
            let msg = "a byte of a string cannot be assigned; build a new string".to_string();
            self.error(cx, "E0407", s, msg, None);
            return;
        }
        if !self.writable(s, target.spot.as_ref(), cx) {
            return;
        }
        if let (Some(var), Some(spot)) = (target.var(), &target.spot) {
            self.may_write(var, &spot.path, "changed", s, cx);
            cx.note_write(var, &spot.path, None);
        }
    }
}

/// The note on a part of a list, `v[a..b]`, that is lent to be changed where it is.
pub(super) const PART: &str = "part where it is";

/// Whether it names a part of a list.
pub(super) fn is_part(n: &Node) -> bool {
    n.kind == Kind::Index && n.kids[1].kind == Kind::Range
}

/// Whether a place is in a part of a list that is not lent itself: `v[1..][0]`.
fn is_in_copy(n: &Node) -> bool {
    match n.kind {
        Kind::Index if is_part(n) => !is_lent_part(n),
        Kind::Index | Kind::Field | Kind::Ref | Kind::AssignIndex => is_in_copy(&n.kids[0]),
        _ => false,
    }
}

/// Notes that the part of a list is lent to be changed, and is no list of its own.
pub(super) fn lend_part(n: &Node) {
    n.target.set(Ty::named(PART));
}

/// Whether it is a part of a list that is lent to be changed.
pub(crate) fn is_lent_part(n: &Node) -> bool {
    is_part(n) && matches!(n.target.get(), Some(Ty::Named(PART, _)))
}

/// The note on an element of a map that is added with a value to start from when it is
/// missing. No function has this name.
pub(crate) const FRESH: &str = "fresh entry";

fn part_name(name: &str, path: &str) -> String {
    if path.is_empty() {
        name.to_string()
    } else {
        format!("{name}.{path}")
    }
}

/// A fix that hands over a copy where a value was moved away, which works when a
/// plain name was handed over there.
fn clone_where_moved(cx: &Cx<'_>, m: &Moved<'_>, whole: &str) -> Option<Fix> {
    if m.by.kind != Kind::Var {
        return None;
    }
    let borrow = Node::new(Kind::Ref, "&", vec![m.by.clone()]);
    let call = Node::new(Kind::Call, "clone", vec![borrow]);
    Some(Fix::new(
        format!("hand over a copy of `{whole}` there"),
        PatchOp::replace(cx.path_of(m.by)?, m.by.hash(), print_snippet(&call)),
    ))
}

/// An element of what `base` stands for.
fn element(base: Looked, ty: Ty) -> Looked {
    let spot = match base.spot {
        Some(s) => Spot {
            movable: Movable::Element,
            ..s
        },
        None => Spot {
            var: None,
            path: String::new(),
            writable: Writable::Temporary,
            movable: Movable::Element,
        },
    };
    Looked {
        ty,
        spot: Some(spot),
    }
}

/// A fix that lets the function change what its parameter `at` borrows.
fn lend_mutably(f: &Node, at: usize) -> Option<Fix> {
    let ty = f.kids[0].kids.get(at).map(|p| &p.kids[0])?;
    let better = format!("&mut {}", ty.val.strip_prefix('&')?);
    let path = format!("{}/params/{at}/type", f.val);
    Some(Fix::new(
        format!("make the parameter `{better}`"),
        PatchOp::replace(path, ty.hash(), better),
    ))
}
