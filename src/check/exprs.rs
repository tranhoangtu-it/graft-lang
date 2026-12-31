//! Expressions that make a value: literals, operators, struct literals, arrays, `?`.

use crate::ast::{Kind, Node, MAX_ARRAY_LEN};
use crate::diag::Fix;
use crate::patch::PatchOp;
use crate::types::{is_tuple, Ty, BIG, I128, LEN, RANGE, SEALED_TYPES, U128, U64};

use super::calls::bytes_of_character;
use super::context::Cx;
use super::types::Position;
use super::{foreign, Checker};

/// Whether the node is made of integer literals only, so that it can stand for a
/// floating point number as well.
pub(super) fn is_int_literal(n: &Node) -> bool {
    match n.kind {
        Kind::Int => true,
        Kind::Unary => n.val == "-" && is_int_literal(&n.kids[0]),
        Kind::Binary => {
            matches!(n.val.as_str(), "+" | "-" | "*" | "/") && n.kids.iter().all(is_int_literal)
        }
        _ => false,
    }
}

/// Whether the node is made of literals that can stand for a number of type `ty` as well,
/// although they would be one of another type by themselves.
pub(super) fn is_literal_for(n: &Node, ty: Ty) -> bool {
    fn has_no_type(n: &Node) -> bool {
        match n.kind {
            Kind::Int | Kind::Float => true,
            Kind::Unary => n.val == "-" && has_no_type(&n.kids[0]),
            Kind::Binary => {
                matches!(n.val.as_str(), "+" | "-" | "*" | "/") && n.kids.iter().all(has_no_type)
            }
            _ => false,
        }
    }
    match ty {
        Ty::F32 => has_no_type(n),
        U128 | I128 => super::wide::is_literal(n),
        _ => is_int_literal(n),
    }
}

fn is_comparison(op: &str) -> bool {
    matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=")
}

/// Whether numbers that are no characters lie between the ends of a range, both of which are
/// written there. It is a list of the others then: a range goes from each number to the next.
fn leaves_out(range: &Node) -> bool {
    let of = |n: &Node| match n.kind {
        Kind::Char => n.val.chars().next(),
        Kind::Var if n.val == "char::MAX" => Some(char::MAX),
        _ => None,
    };
    let ends = (of(&range.kids[0]), of(&range.kids[1]));
    matches!(ends, (Some(from), Some(to)) if from <= '\u{D7FF}' && to >= '\u{E000}')
}

impl<'s> Checker<'s> {
    /// The type of an expression that makes its value on the spot.
    pub(super) fn compute<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let want = want.map(|t| cx.resolve(t));
        match n.kind {
            Kind::Int if crate::ast::int_value(&n.val).is_none() => self.large_number(n, want, cx),
            Kind::Int
                if matches!(
                    want,
                    Some(Ty::F64 | Ty::F32 | BIG | U128 | I128 | Ty::Int(_))
                ) =>
            {
                want
            }
            Kind::Int => Some(cx.written_number(want)),
            // Between single quotes stands what its place calls for: a character, its number
            // or a text of one character.
            Kind::Char => Some(match want.map(Ty::target) {
                Some(ty @ (Ty::I64 | Ty::Int(_) | Ty::Unkinded(_) | Ty::String)) => ty,
                _ => Ty::Char,
            }),
            Kind::Float => Some(want.filter(|t| *t == Ty::F32).unwrap_or(Ty::F64)),
            Kind::Bool => Some(Ty::Bool),
            Kind::Str => {
                self.no_template(n, cx);
                Some(Ty::String)
            }
            Kind::Unary => self.unary(n, want, cx),
            Kind::Binary => self.binary(n, want, cx),
            Kind::Call => self.call(n, want, cx),
            Kind::ArrayLit | Kind::ArrayRepeat => self.array(n, want, false, cx),
            Kind::StructLit => self.struct_literal(n, want, cx),
            Kind::Try => self.propagate(n, want, cx),
            Kind::As => {
                let to = self.child(n, 1, cx, |c, t, cx| c.check_type(t, Position::Variable, cx));
                self.child(n, 0, cx, |c, x, cx| match to {
                    Some(to) => c.expect(x, to, "value", cx),
                    None => c.value(x, None, cx),
                });
                to
            }
            Kind::If => self.if_value(n, want, cx),
            Kind::Match => self.match_value(n, want, cx),
            Kind::Loop => self.loop_value(n, want, cx),
            Kind::Lambda => self.lambda(n, want, cx),
            // `list.drain(1..)`, up to the end that the function knows.
            Kind::Range if n.val == "a.." && want.is_some_and(Ty::is_range) => {
                self.ends(n, Ty::I64, cx);
                want
            }
            Kind::Range if n.val == "a.." => Some(self.open_range(n, cx)),
            Kind::Range => {
                if n.kids.len() < 2 {
                    let msg = "a range without a start or an end can only say which part of a list or a string is meant: `v[1..]`"
                        .to_string();
                    self.error(cx, "E0002", n, msg, None);
                    return None;
                }
                // One of 128 bits is a list: a range has room for the usual numbers only.
                match self.both_ends(n, cx) {
                    wide if wide.is_wide() => Some(Ty::Vec(wide.leak())),
                    Ty::Char if leaves_out(n) => Some(Ty::Vec(&Ty::Char)),
                    kind => Some(Ty::range_of(kind)),
                }
            }
            Kind::Ref if n.val == "&mut" && matches!(want, None | Some(Ty::Infer(_))) => {
                self.lent_on(n, None, true, cx)
            }
            Kind::Ref => {
                self.stray_borrow(n, cx);
                None
            }
            Kind::While => {
                let msg = "a `loop` has a value only if a `break` gives it one: `break value;`";
                self.error(cx, "E0002", n, msg.to_string(), None);
                None
            }
            _ => {
                let msg = format!("a {} is not a value", n.kind.name());
                self.error(cx, "E0002", n, msg, None);
                None
            }
        }
    }

    /// The ends of a range, which are called for as `kind`.
    pub(super) fn ends<'a>(&mut self, n: &'a Node, kind: Ty, cx: &mut Cx<'a>) {
        for i in 0..n.kids.len() {
            self.child(n, i, cx, |c, x, cx| {
                c.expect(x, kind, "end of the range", cx)
            });
        }
        cx.note(n, RANGE);
    }

    /// `&x` where no borrow can be.
    fn stray_borrow<'a>(&mut self, n: &'a Node, cx: &mut Cx<'a>) {
        let inner = &n.kids[0];
        let found = self.child(n, 0, cx, |c, t, cx| c.look(t, None, cx));
        let owned = found.is_some_and(|l| l.spot.is_some() && self.sigs.is_owned(cx.resolve(l.ty)));
        if n.val == "&mut" && owned {
            // Going on with a copy would leave the changes behind.
            let msg = "a variable stays the name of the place it was declared for, so it cannot get another one; walk on with an index, or in a function that calls itself with `&mut ..`";
            self.error(cx, "E0403", n, msg.to_string(), None);
            return;
        }
        let new = if owned {
            Node::new(Kind::Call, "clone", vec![n.clone()])
        } else {
            inner.clone()
        };
        let what = if owned {
            "copy it with `clone`"
        } else {
            "use the value itself"
        };
        let fix = self.swap(cx, n, &new, what.to_string());
        let msg = format!(
            "a borrow such as `{}x` can only be an argument of a call, or what `match` and `for` look into",
            n.val.replace("mut", "mut ")
        );
        self.error(cx, "E0403", n, msg, Some(fix));
    }

    fn unary<'a>(&mut self, n: &'a Node, want: Option<Ty>, cx: &mut Cx<'a>) -> Option<Ty> {
        if let Some(ty) = super::wide::least(n, want, cx) {
            return Some(ty);
        }
        let hint = want.filter(|t| t.is_scalar() || t.is_wide());
        let looked = self.child(n, 0, cx, |c, x, cx| c.look(x, hint, cx))?;
        let looked = self.through(&n.kids[0], looked, cx);
        if let Some(found) = self.own_operator(n, &looked, want, cx) {
            return found;
        }
        let ty = cx.resolve(looked.ty);
        let fits = match n.val.as_str() {
            _ if ty.is_wide() => true,
            "-" => ty.is_whole() || ty.has_point() || ty == BIG || Self::is_numeric(ty, cx),
            _ => ty.is_whole() || ty == Ty::Bool,
        };
        if fits && n.val == "!" && !self.sigs.runtime && (ty == LEN || cx.is_position(ty)) {
            // The upper bits of a length are 0, so it is no length any more, as with `wrapping_neg`.
            return Some(U64);
        }
        if n.val == "!" {
            cx.turns_bits(ty);
        }
        if fits {
            return Some(ty);
        }
        let takes = if n.val == "-" {
            "a number"
        } else {
            "a `bool` or an `i64`"
        };
        let msg = format!("`{}` takes {takes}, found `{}`", n.val, ty.name());
        self.error(cx, "E0201", n, msg, None);
        None
    }

    fn binary<'a>(&mut self, n: &'a Node, want: Option<Ty>, cx: &mut Cx<'a>) -> Option<Ty> {
        let op = n.val.as_str();
        if matches!(op, "&&" | "||") {
            self.child(n, 0, cx, |c, x, cx| c.expect(x, Ty::Bool, "operand", cx));
            // The right side runs only sometimes.
            let without = cx.flow.clone();
            self.child(n, 1, cx, |c, x, cx| c.expect(x, Ty::Bool, "operand", cx));
            cx.flow = without.join(cx.flow.clone());
            return Some(Ty::Bool);
        }
        let is_hint = |t: &Ty| matches!(t, Ty::F64 | Ty::F32 | Ty::Int(_) | Ty::Unkinded(_));
        let hint = want.filter(|t| is_hint(t) || t.is_wide());
        let hint = hint.filter(|_| !is_comparison(op));
        let left = self.child(n, 0, cx, |c, x, cx| c.look(x, hint, cx));
        let left = left.map(|l| self.through(&n.kids[0], l, cx));
        if let Some(found) = left
            .as_ref()
            .and_then(|l| self.own_operator(n, l, want, cx))
        {
            return found;
        }
        let first = left.as_ref().and_then(|l| l.operand(0, cx));
        let hint = left.as_ref().map(|l| cx.resolve(l.ty));
        // A `big` and an `i64` go together, so neither says what the other side must be.
        let hint = hint.filter(|t| match n.kids[1].kind {
            Kind::Char => true,
            Kind::Int => *t != BIG,
            _ => !matches!(*t, BIG | Ty::I64 | Ty::Unkinded(_)),
        });
        // By how many bits something is moved is a number of any kind.
        let hint = hint.filter(|t| !(t.is_wide() && matches!(op, "<<" | ">>")));
        let right = self.child(n, 1, cx, |c, x, cx| c.look(x, hint, cx));
        let right = right.map(|r| self.through(&n.kids[1], r, cx));
        self.undisturbed(n, first.as_slice(), cx);
        let (mut left, right) = (left?, right?);
        let right_ty = cx.resolve(right.ty);
        if let Some(found) = self.operator_of_number(n, &left, right_ty, want, cx) {
            return found;
        }
        // A literal beside a number with a point is one as well, and so is one beside a wide one.
        let types = (cx.resolve(left.ty), cx.resolve(right.ty));
        let is_open = |t: &Ty| t.is_wide() || matches!(t, Ty::Unkinded(_));
        let is_other = |t: &Ty| t.has_point() || is_open(t) && !matches!(op, "<<" | ">>");
        let beside = Some(types.1).filter(|t| is_other(t) && *t != types.0);
        if let Some(ty) = beside.filter(|t| is_literal_for(&n.kids[0], *t)) {
            left = self.child(n, 0, cx, |c, x, cx| c.look(x, Some(ty), cx))?;
        }
        if is_comparison(op) {
            self.byte_and_character(&n.kids[0], &n.kids[1], n, cx);
            self.byte_and_character(&n.kids[1], &n.kids[0], n, cx);
        }
        self.operand_types(n, op, left.ty, right.ty, 1, cx)
    }

    /// Reports the comparison of a byte of a string with a character that no byte is.
    pub(super) fn byte_and_character(&mut self, byte: &Node, c: &Node, n: &Node, cx: &Cx<'_>) {
        let of_string = |b: &Node| b.kids[0].ty.get().map(Ty::target) == Some(Ty::String);
        let is_byte = byte.kind == Kind::Index && of_string(byte);
        if let Some(size) = bytes_of_character(c).filter(|_| is_byte) {
            let msg = format!(
                "`s[i]` is one byte of a string, and `'{}'` takes {size} of them; `codes(s)` gives the characters as numbers, `chars(s)` as strings",
                c.val
            );
            self.error(cx, "E0201", n, msg, None);
        }
    }

    /// The type of `left op right`. `at` is the child of `n` on the right side.
    pub(super) fn operand_types<'a>(
        &mut self,
        n: &'a Node,
        op: &str,
        left: Ty,
        right: Ty,
        at: usize,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let (left, right) = (cx.resolve(left), cx.resolve(right));
        let can_grow = |t: Ty| t == BIG || t.is_whole();
        if (left == BIG || right == BIG) && can_grow(left) && can_grow(right) {
            if is_comparison(op) {
                return Some(Ty::Bool);
            }
            if matches!(op, "+" | "-" | "*" | "/" | "%") {
                return Some(BIG);
            }
        }
        let is_open = |t: Ty| matches!(t, Ty::Unkinded(_));
        let (left, right) = match (is_open(left) || is_open(right)) && !matches!(op, "<<" | ">>") {
            true if cx.unify(left, right) => (cx.resolve(left), cx.resolve(right)),
            _ => (left, right),
        };
        // One of 128 bits may have said what the other is.
        if let Some(found) = super::wide::operation(op, left, right) {
            return Some(found);
        }
        // A character counts as its number, and can be added to a text.
        let is_number = |t: Ty| t.is_whole() || t == Ty::Char;
        if left != right && is_number(left) && is_number(right) || left == Ty::Char && left == right
        {
            let kind = |t: Ty| if t == Ty::Char { Ty::I64 } else { t };
            return Some(match op {
                _ if is_comparison(op) => Ty::Bool,
                "<<" | ">>" => kind(left),
                _ => kind(left).with_whole(kind(right)),
            });
        }
        if (left, right, op) == (Ty::String, Ty::Char, "+") {
            return Some(Ty::String);
        }
        if is_comparison(op) && left != right && self.compared_apart(n, op, (left, right), cx) {
            return None;
        }
        let lists = match (left.element(), right.element()) {
            (Some(a), Some(b)) => cx.unify(a, b),
            _ => false,
        };
        if !lists && !cx.unify(left, right) {
            // Converting to `f64` loses nothing, so that side gets the fix.
            let is_wider = left.is_whole() && right.has_point();
            // What has become an `f64` is what a literal without a type started.
            let is_started = left == Ty::I64 && right.is_wide();
            let is_wider = is_wider || is_started || (left, right) == (Ty::F64, Ty::F32);
            if is_wider && n.kind == Kind::Binary {
                self.child(n, 0, cx, |c, x, cx| {
                    c.mismatch(cx, x, right, left, &format!("left side of `{op}`"));
                });
            } else {
                self.child(n, at, cx, |c, x, cx| {
                    c.mismatch(cx, x, left, right, &format!("right side of `{op}`"));
                });
            }
            return None;
        }
        let ty = cx.resolve(left);
        if is_comparison(op) {
            if matches!(ty, Ty::Fn(..)) {
                let msg = "functions cannot be compared".to_string();
                self.error(cx, "E0201", n, msg, None);
            }
            self.comparable(n, ty, cx);
            return Some(Ty::Bool);
        }
        let result = match op {
            "+" if ty == Ty::String => true,
            "+" | "-" | "*" | "/" | "%" if ty == BIG => true,
            "+" | "-" | "*" | "/" | "%" if Self::is_numeric(ty, cx) => true,
            "+" | "-" | "*" | "/" | "%" => ty.is_whole() || ty.has_point(),
            // Both sides are worked out, unlike with `&&` and `||`.
            "&" | "|" | "^" if ty == Ty::Bool => true,
            _ => ty.is_whole(),
        };
        if result {
            return Some(ty);
        }
        let hint = match (ty, op) {
            (Ty::Vec(_), "+") => "; `append` adds the elements of one `vec` to another",
            (Ty::Param(_), _) => {
                "; a value of a type parameter can be compared, cloned, hashed and printed, and with `T: number` it is one of the numbers"
            }
            (Ty::Infer(_), _) => "; its type is not known here, declare it with one",
            _ => "",
        };
        let takes = if matches!(op, "+" | "-" | "*" | "/" | "%") {
            "numbers"
        } else {
            "`i64`s"
        };
        let msg = format!("`{op}` takes {takes}, found `{}`{hint}", ty.name());
        self.error(cx, "E0201", n, msg, None);
        None
    }

    /// `[a, b, c]` or `[value; count]`: a `vec`, or an array in a `let` or a constant, where
    /// `in_place` is set, that is declared as one.
    pub(super) fn array<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        in_place: bool,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let want = want.map(|t| cx.resolve(t));
        let repeat = n.kind == Kind::ArrayRepeat;
        let elem = match want.and_then(Ty::element) {
            Some(e) => e,
            None => cx.fresh(),
        };
        let mut fine = true;
        let values = if repeat { 1 } else { n.kids.len() };
        for i in 0..values {
            let hint = cx.resolve(elem);
            fine &= self
                .child(n, i, cx, |c, x, cx| {
                    let got = c.value(x, Some(hint), cx)?;
                    if got == Ty::Unit {
                        c.error(cx, "E0207", x, "this holds no value".to_string(), None);
                        return None;
                    }
                    if !c.goes_into(x, elem, got, cx) {
                        c.mismatch(cx, x, elem, got, "element");
                        return None;
                    }
                    Some(got)
                })
                .is_some();
        }
        if repeat {
            let count = cx.position();
            self.child(n, 1, cx, |c, x, cx| c.expect(x, count, "count", cx));
        }
        if !fine {
            return None;
        }
        let elem = cx.resolve(elem);
        if super::lending::has_place(elem) {
            self.error(cx, "E0403", n, super::lending::KEPT.to_string(), None);
            return None;
        }
        let fixed = !repeat || n.kids[1].kind == Kind::Int;
        if !(in_place && fixed && matches!(want, Some(Ty::Arr(..)))) {
            return Some(Ty::Vec(elem.leak()));
        }
        let len = if repeat {
            n.kids[1].val.parse().unwrap_or(u64::MAX)
        } else {
            n.kids.len() as u64
        };
        if len == 0 || len > MAX_ARRAY_LEN {
            let msg = format!(
                "an array has between 1 and {MAX_ARRAY_LEN} elements; declare it as a `vec<{}>` for {len}",
                elem.name()
            );
            self.error(cx, "E0008", n, msg, None);
            return None;
        }
        Some(Ty::Arr(elem.leak(), len as u32))
    }

    /// `Name { field: value, .. }`
    fn struct_literal<'a>(&mut self, n: &'a Node, want: Option<Ty>, cx: &mut Cx<'a>) -> Option<Ty> {
        let sigs = self.sigs;
        if let Some(found) = self
            .find_variant(&n.val, cx.module)
            .filter(|v| v.at.is_some())
        {
            return self.variant_literal(n, found, want, cx);
        }
        let found = sigs.find_type(&n.val, cx.module);
        let Some((name, def)) = found.and_then(|f| Some((f, sigs.type_def(f)?))) else {
            let is_struct = |name: &&str| {
                let full = sigs.find_type(name, cx.module);
                full.and_then(|f| sigs.type_def(f))
                    .is_some_and(|d| !d.is_enum)
            };
            let structs = sigs.type_names(cx.module).into_iter().filter(is_struct);
            let fix = self.did_you_mean(cx, n, &n.val, structs, str::to_string);
            let hint = match &fix {
                None => self.no_module(&n.val),
                Some(_) => String::new(),
            };
            let msg = format!("unknown struct `{}`{hint}", n.val);
            self.error(cx, "E0504", n, msg, fix);
            return None;
        };
        if def.is_enum || (SEALED_TYPES.contains(&name) && !sigs.runtime) {
            let msg = format!("`{name}` is not a struct; it cannot be built with fields");
            self.error(cx, "E0504", n, msg, None);
            return None;
        }
        let args: Vec<Ty> = def.generics.iter().map(|_| cx.fresh()).collect();
        let ty = Ty::with_args(name, &args);
        self.adopt(ty, want, cx);
        cx.note_target(n, name, &args);
        let mut given = vec![false; def.members.len()];
        let mut has_unknown = false;
        for (i, init) in n.kids.iter().enumerate() {
            cx.path.push((Kind::StructLit, i));
            match def.position(&init.val) {
                Some(at) => {
                    if std::mem::replace(&mut given[at], true) {
                        let msg = format!("field `{}` is given twice", init.val);
                        self.error(cx, "E0510", init, msg, None);
                    }
                    let want = self
                        .sigs
                        .filled(def.members[at].slots[0].ty, &def.generics, &args);
                    let what = match is_tuple(name) {
                        true => format!("`.{}` of the tuple", init.val),
                        false => format!("field `{}`", init.val),
                    };
                    self.child(init, 0, cx, |c, v, cx| {
                        // The places in a tuple are for whoever takes it apart.
                        if v.kind == Kind::Ref && v.val == "&mut" && !is_tuple(name) {
                            let got = c.peel(v, None, cx).map(|l| l.ty);
                            if got.is_some_and(|got| c.keeps_stream(v, got, cx)) {
                                return;
                            }
                        }
                        let got = c.expect(v, want, &what, cx);
                        if let Some(got) = got {
                            cx.goes_where_written(want, got);
                        }
                        let param = def.members[at].slots[0].ty;
                        c.has_room_in(v, param, cx);
                        let place = def.generics.iter().position(|g| Ty::Param(g) == param);
                        if let (Some(place), Some(Ty::Vec(_))) = (place, got.map(|g| cx.resolve(g)))
                        {
                            if sigs.reads_from(name, place) {
                                // `Scanner { input: text.as_bytes() }`
                                let inner = if v.kind == Kind::Ref { &v.kids[0] } else { v };
                                let cursor =
                                    Node::new(Kind::Call, "Cursor::new", vec![inner.clone()]);
                                let how = "read them with a `Cursor`".to_string();
                                let fix = c.swap(cx, v, &cursor, how);
                                let msg = "this is read from, and bytes are read with a `Cursor`";
                                c.error(cx, "E0405", v, msg.to_string(), Some(fix));
                            }
                        }
                        if got == Some(Ty::Unit) && is_tuple(name) {
                            c.error(cx, "E0207", v, "this holds no value".to_string(), None);
                        }
                    });
                }
                None => {
                    self.child(init, 0, cx, |c, v, cx| c.look(v, None, cx));
                    let names: Vec<&str> = def.names().collect();
                    let list = names.join(", ");
                    let wrong = (init.val.as_str(), name);
                    let fix =
                        self.member_you_mean(cx, init, wrong, names.into_iter(), str::to_string);
                    let msg = format!(
                        "struct `{name}` has no field `{}`; its fields are {list}",
                        init.val
                    );
                    self.error(cx, "E0512", init, msg, fix);
                    has_unknown = true;
                }
            }
            cx.path.pop();
        }
        let missing: Vec<String> = def
            .names()
            .zip(&given)
            .filter(|(_, g)| !**g)
            .map(|(f, _)| format!("`{f}`"))
            .collect();
        // The unknown field is most likely the missing one.
        if !missing.is_empty() && !has_unknown {
            let msg = format!("missing in `{name}`: {}", missing.join(", "));
            self.error(cx, "E0510", n, msg, None);
        }
        Some(ty)
    }

    /// `Name::Variant { name: value, .. }`
    fn variant_literal<'a>(
        &mut self,
        n: &'a Node,
        found: super::variants::Variant,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let sigs = self.sigs;
        let def = sigs.type_def(found.owner)?;
        let at = found.at?;
        let args: Vec<Ty> = def.generics.iter().map(|_| cx.fresh()).collect();
        let ty = Ty::with_args(found.owner, &args);
        self.adopt(ty, want, cx);
        cx.note_target(
            n,
            &format!("{}::{}", found.owner, def.members[at].name),
            &args,
        );
        let names = def.names_inside(at);
        let types = def.types_inside(at, &args);
        let mut given = vec![false; names.len()];
        for (i, init) in n.kids.iter().enumerate() {
            cx.path.push((Kind::StructLit, i));
            match names.iter().position(|name| *name == init.val) {
                Some(at) if !std::mem::replace(&mut given[at], true) => {
                    self.child(init, 0, cx, |c, v, cx| {
                        c.expect(v, types[at], &format!("`{}`", init.val), cx)
                    });
                }
                Some(_) => {
                    let msg = format!("`{}` is given twice", init.val);
                    self.error(cx, "E0510", init, msg, None);
                }
                None => {
                    let list = names.join(", ");
                    let names = names.iter().copied().filter(|n| !n.is_empty());
                    let wrong = (init.val.as_str(), found.owner);
                    let fix = self.member_you_mean(cx, init, wrong, names, str::to_string);
                    let msg = match list.trim_matches([',', ' ']).is_empty() {
                        true => format!("the values of `{}` have no names; write `{0}(..)`", n.val),
                        false => format!("`{}` has no `{}`; it has {list}", n.val, init.val),
                    };
                    self.error(cx, "E0512", init, msg, fix);
                    given.fill(true);
                }
            }
            cx.path.pop();
        }
        let missing = names.iter().zip(&given).filter(|(_, g)| !**g);
        let missing: Vec<String> = missing.map(|(f, _)| format!("`{f}`")).collect();
        if !missing.is_empty() {
            let msg = format!("missing in `{}`: {}", n.val, missing.join(", "));
            self.error(cx, "E0510", n, msg, None);
        }
        Some(ty)
    }

    /// Takes over what the place of a value says about the type arguments of its
    /// type, before the parts of the value are looked at.
    pub(super) fn adopt(&mut self, ty: Ty, want: Option<Ty>, cx: &mut Cx<'_>) {
        let same = match (ty, want.map(|t| cx.resolve(t))) {
            (Ty::Named(a, _), Some(Ty::Named(b, _))) => a == b,
            (Ty::Vec(_), Some(Ty::Vec(_))) => true,
            // `let v: [u8; 2] = texts.map(|t| t.parse().unwrap_or(0));`
            (Ty::Vec(e), Some(Ty::Arr(of, _))) if cx.has_kinds => {
                cx.unify(*e, *of);
                false
            }
            // `fold(Vec::new(), ..)`, whose lambda has to know what is in the list.
            (Ty::Infer(_), Some(want @ Ty::Vec(_))) => !want.is_open(),
            _ => false,
        };
        if let (true, Some(want)) = (same, want) {
            cx.unify(ty, want);
        }
    }

    /// `value?`: what an `option` or a `result` holds, or an early return.
    fn propagate<'a>(&mut self, n: &'a Node, want: Option<Ty>, cx: &mut Cx<'a>) -> Option<Ty> {
        let want = Self::tried(&n.kids[0], want, cx);
        let inside = self.child(n, 0, cx, |c, x, cx| c.looked_at_inside(x, cx));
        let got = match inside {
            Some(ty) => Ty::with_args("option", &[ty]),
            None => self.child(n, 0, cx, |c, x, cx| c.value(x, want, cx))?,
        };
        let got = cx.resolve(got);
        let (inner, error) = match got {
            Ty::Named("option", [t]) => (*t, None),
            Ty::Named("result", [t, e]) => (*t, Some(*e)),
            _ => {
                let msg = format!(
                    "`?` takes an `option` or a `result`, found `{}`",
                    got.name()
                );
                self.error(cx, "E0801", n, msg, None);
                return None;
            }
        };
        let mut ret = cx.resolve(cx.ret);
        if let Ty::Infer(_) = ret {
            // The first `?` of a lambda says what it returns.
            let value = cx.fresh();
            let whole = match error {
                Some(e) => Ty::with_args("result", &[value, e]),
                None => Ty::with_args("option", &[value]),
            };
            cx.unify(ret, whole);
            ret = whole;
        }
        let fits = match (ret, error) {
            (Ty::Named("option", _), None) => true,
            (Ty::Named("result", [_, wanted]), Some(e)) => {
                self.leave_with(n, *wanted, e, cx);
                true
            }
            _ => false,
        };
        if !fits {
            let needs = match error {
                Some(e) => format!("result<.., {}>", cx.resolve(e).name()),
                None => "option<..>".to_string(),
            };
            let msg = format!(
                "`?` returns early with what is missing, so the function has to return a `{needs}`, not `{}`",
                ret.name()
            );
            self.error(cx, "E0802", n, msg, None);
        }
        Some(inner)
    }

    /// A name that stands for a variant without values, such as `none`. `None` when
    /// it is not one, `Some(None)` when it is and something is wrong.
    pub(super) fn variant_value<'a>(&mut self, n: &'a Node, cx: &mut Cx<'a>) -> Option<Option<Ty>> {
        let found = match self.find_variant(&n.val, cx.module) {
            Some(f) => f,
            None => {
                let better = foreign::variant(&n.val)?;
                let mut renamed = n.clone();
                renamed.val = better.to_string();
                let fix = self.swap(cx, n, &renamed, format!("write `{better}`"));
                let msg = format!("unknown variable `{}`", n.val);
                self.error(cx, "E0101", n, msg, Some(fix));
                return Some(None);
            }
        };
        Some(self.make_variant(n, found, None, cx))
    }

    /// A fix that writes the type `ty` into the `let` that declares a variable.
    pub(super) fn declare_as(&self, cx: &Cx<'_>, decl: Option<&Node>, ty: Ty) -> Option<Fix> {
        let node = decl.filter(|d| d.kind != Kind::LetTuple)?;
        let mut path = cx.path_of(node)?;
        path.push_str("/type");
        Some(Fix::new(
            format!("declare `{}` as `{}`", node.val, ty.name()),
            PatchOp::replace(path, node.kids[0].hash(), ty.name()),
        ))
    }
}
