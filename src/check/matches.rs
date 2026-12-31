//! `match`: what a pattern may be for the value it looks at, what it binds, and
//! whether the arms cover every case.

use crate::ast::{self, Kind, Node};
use crate::defs::{last_part, TypeDef};
use crate::names;
use crate::suggest::suggest;
use crate::types::{is_tuple, Ty, BIG, LEN, SEALED_TYPES, U64};

use super::binds::Source;
use super::cases::{Pat, Table, TooInvolved};
use super::context::{Cx, Held};
use super::places::{Looked, Movable};
use super::variants::Variant;
use super::wide::number;
use super::{foreign, Checker};
use crate::ast::OTHER_LENGTH;

/// How the arms get at what they bind.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// They take it over.
    Take,
    /// They look at it.
    Look,
    /// They can change it in place.
    Change,
}

/// The variants of an enum: its name, what is declared, and the type arguments.
type Enum<'s> = (&'static str, &'s TypeDef, &'static [Ty]);

/// What is matched: the value, or a part of it for a pattern inside of another one.
#[derive(Clone, Copy)]
struct Subject<'s, 'a> {
    ty: Ty,
    /// The expression, when what the arms bind is borrowed from it.
    lender: Option<&'a Node>,
    /// Its variants, for an enum, and the type arguments.
    def: Option<Enum<'s>>,
    mode: Mode,
    /// Whether it is a variable of `Cx::lent_objects`.
    is_lent_object: bool,
}

impl<'a> Subject<'_, 'a> {
    fn source(&self) -> Source<'a> {
        Source {
            mutable: false,
            decl: None,
            lender: self.lender,
        }
    }
}

/// Whether a pattern is one for a struct with the names of its fields.
fn names_fields(p: &Node) -> bool {
    match ast::named(p) {
        Some((_, what)) => names_fields(what),
        None if p.kind == Kind::OneOf => p.kids.iter().any(names_fields),
        None => p.kids.first().is_some_and(|k| k.kind == Kind::FieldInit),
    }
}

/// The number a literal pattern stands for.
pub(crate) fn literal(n: &Node) -> Option<i64> {
    match n.kind {
        Kind::Int => crate::ast::int_value(&n.val),
        Kind::Char => n.val.chars().next().map(|c| i64::from(u32::from(c))),
        Kind::Unary => Some(literal(&n.kids[0])?.wrapping_neg()),
        _ => None,
    }
}

impl<'s> Checker<'s> {
    /// `match` as a statement, or with `result` as a value of that type.
    pub(super) fn match_<'a>(&mut self, n: &'a Node, result: Option<Ty>, cx: &mut Cx<'a>) {
        let since = cx.lent.len();
        let looked = self.child(n, 0, cx, |c, x, cx| c.peel(x, None, cx));
        let lent = since..cx.lent.len();
        let looked = looked.map(|l| self.through(&n.kids[0], l, cx));
        let Some(looked) = looked else {
            // The arms cannot be understood without the type; nothing after them is
            // known to be reached.
            cx.stop();
            return;
        };
        let gives_place = result.is_some_and(|t| super::lending::has_place(cx.resolve(t)));
        let Some(mut subject) = self.subject(n, &looked, gives_place, cx) else {
            return;
        };
        let before = cx.flow.clone();
        let mut takes = subject.mode == Mode::Take && looked.spot.is_some();
        let mut after = before.clone();
        after.reachable = false;
        // What the patterns so far ask, `None` after one with an error.
        let mut rows: Option<Vec<Vec<Pat>>> = Some(Vec::new());
        for i in 1..n.kids.len() {
            let arm = &n.kids[i];
            let guard = ast::guard(arm);
            // An arm above may have made what the value is in one that only looks.
            let owner = looked.var().and_then(|v| cx.vars[v].ty);
            if takes && matches!(owner, Some(Ty::Ref(..))) {
                takes = false;
                subject.mode = Mode::Look;
                subject.lender = Some(&n.kids[0]);
            }
            // An arm that takes nothing leaves the value where it is.
            let gone = takes && guard.is_none() && self.binds_owned(arm, subject.ty, cx);
            let goes_later = guard.is_some() && subject.mode == Mode::Take;
            // One with a condition may leave the value to the next arm.
            let subject = match guard.is_some() && subject.mode == Mode::Take {
                true => Subject {
                    mode: Mode::Look,
                    lender: Some(&n.kids[0]),
                    ..subject
                },
                false => subject,
            };
            cx.flow = before.clone();
            let taker = gone.then(|| cx.new_taker(&n.kids[0]));
            if gone {
                self.child(n, 0, cx, |c, x, cx| c.take(x, &looked, taker, cx));
            }
            let scope = cx.scope.len();
            for p in ast::patterns(arm) {
                self.byte_and_character(&n.kids[0], p, p, cx);
            }
            self.child(n, i, cx, |c, arm, cx| {
                let held = cx.held.len();
                let first = cx.vars.len();
                c.arm(arm, &subject, &looked, taker, &lent, cx);
                c.reached(arm, subject.ty, &mut rows, cx);
                let last = arm.kids.len() - 1;
                if guard.is_some() {
                    c.condition(arm, last - 1, cx);
                }
                if goes_later && c.goes_to_arm(first, cx) {
                    cx.held.truncate(held);
                    c.consume(&n.kids[0], &looked, cx);
                }
                c.child(arm, last, cx, |c, b, cx| c.block_with(b, result, cx));
                cx.held.truncate(held);
            });
            cx.scope.truncate(scope);
            after = after.join(cx.flow.clone());
        }
        cx.flow = after;
        if let Some(rows) = rows {
            self.all_cases(n, subject.ty, &rows, cx);
        }
    }

    /// What an arm with a condition has names for is its own once the condition holds. Something
    /// with a function `drop` is handed on then, since there is no copy of it that could be.
    fn goes_to_arm(&self, first: usize, cx: &mut Cx<'_>) -> bool {
        let seen = |ty: Option<Ty>| match ty {
            Some(Ty::Ref(t, false)) => Some(*t),
            _ => None,
        };
        let types: Vec<Option<Ty>> = cx.vars[first..].iter().map(|v| seen(v.ty)).collect();
        let has_drop = |t: &Ty| self.sigs.with_drop(cx.resolve(*t)).is_some();
        if !types.iter().flatten().any(has_drop) {
            return false;
        }
        for (var, ty) in cx.vars[first..].iter_mut().zip(types) {
            if ty.is_some() {
                var.ty = ty;
                var.lender = None;
            }
        }
        true
    }

    /// The condition of an arm, which may be the last thing that happens in it.
    fn condition<'a>(&mut self, arm: &'a Node, at: usize, cx: &mut Cx<'a>) {
        let moved = cx.flow.moved.len();
        self.child(arm, at, cx, |c, guard, cx| {
            c.child(guard, 0, cx, |c, x, cx| {
                c.expect(x, Ty::Bool, "condition", cx)
            });
            if let Some(m) = cx.flow.moved.get(moved) {
                let msg = format!(
                    "the condition of an arm only looks at values, and this moves `{}` away; pass `&{0}` or `clone(&{0})`",
                    cx.vars[m.var].name
                );
                c.error(cx, "E0604", guard, msg, None);
            }
        });
    }

    /// Notes what the patterns of an arm ask, and reports one no value gets to.
    fn reached(&mut self, arm: &Node, ty: Ty, rows: &mut Option<Vec<Vec<Pat>>>, cx: &mut Cx<'_>) {
        for (i, p) in ast::patterns(arm).iter().enumerate() {
            let asked = self.asked(p, ty, cx);
            let (Some(before), Some(asked)) = (rows.as_mut(), asked) else {
                *rows = None;
                return;
            };
            // `_` after all variants does no harm, and says that the rest was thought of.
            let is_rest = asked == Pat::Any && !before.iter().any(|r| r[0] == Pat::Any);
            let row = vec![asked];
            let mut table = Table::new(self);
            if let (false, Ok(false)) = (is_rest, table.is_reached(before, &row, &[ty])) {
                let all = matches!(table.missing(before, &[ty]), Ok(None));
                let msg = match all {
                    true => "this arm is never reached: the ones above cover every case",
                    false => "this case is covered by an arm above",
                };
                cx.path.push((Kind::Arm, i));
                self.error(cx, "E0705", p, msg.to_string(), None);
                cx.path.pop();
            }
            if ast::guard(arm).is_none() {
                before.push(row);
            }
        }
    }

    fn subject<'a>(
        &mut self,
        n: &'a Node,
        looked: &Looked,
        gives_place: bool,
        cx: &mut Cx<'a>,
    ) -> Option<Subject<'s, 'a>> {
        let patterns = n.kids[1..].iter().flat_map(ast::patterns);
        let ty = cx.matched_as(cx.resolve(looked.ty), patterns.clone());
        let is_unknown = |t: &Ty| matches!(t, Ty::Infer(_));
        let parts = ty.tuple_parts().unwrap_or_default();
        let ty = match is_unknown(&ty) || parts.iter().any(|t| is_unknown(&cx.resolve(*t))) {
            true => {
                for p in patterns {
                    if let Some(told) = self.told_by(p, cx) {
                        cx.unify(ty, told);
                    }
                }
                cx.resolve(ty)
            }
            false => ty,
        };
        let def = self.enum_of(ty);
        let value = &n.kids[0];
        // A pattern can name the fields of a struct.
        let is_struct = matches!(ty, Ty::Named(name, _) if !SEALED_TYPES.contains(&name))
            && n.kids[1..].iter().flat_map(ast::patterns).any(names_fields);
        // One that only gives the value a name takes any, and so does a constant of its type.
        let is_constant =
            |p: &Node| p.kids.is_empty() && self.sigs.find_constant(&p.val, cx.module).is_some();
        let is_named = |p: &Node| {
            p.val == "_" && p.kids.is_empty() || self.is_new_name(p, cx) || is_constant(p)
        };
        // Elements are looked at where they are: none can be taken out of a list.
        let asks_for_elements = (n.kids[1..].iter())
            .flat_map(ast::patterns)
            .any(ast::asks_for_elements);
        let supported = def.is_some()
            || asks_for_elements && ty.element().is_some()
            || (n.kids[1..].iter())
                .flat_map(ast::patterns)
                .all(|p| p.kind == Kind::Pattern && is_named(p))
            || is_struct
            || ty.tuple_parts().is_some()
            || ty.is_whole()
            || ty.is_wide()
            || matches!(ty, Ty::Char | Ty::Bool | Ty::String | BIG);
        if !supported && self.led_match(n, ty, cx) {
            return None;
        }
        if !supported {
            let hint = match ty {
                Ty::F64 | Ty::F32 => "; compare numbers with a point by `if`",
                Ty::Infer(_) => "; its type is not known here",
                Ty::Named(..) => "; the fields of a struct are read by name",
                _ => "",
            };
            let msg = format!(
                "`match` looks into enums, whole numbers, characters, `bool`s and strings, found `{}`{hint}",
                ty.name()
            );
            cx.path.push((Kind::Match, 0));
            self.error(cx, "E0701", value, msg, None);
            cx.path.pop();
            return None;
        }
        let lent = value.kind == Kind::Ref;
        let mode = if looked.spot.is_none() {
            // `match &make() { .. }` only looks at what was made, which goes with the statement.
            match asks_for_elements || lent {
                true => Mode::Look,
                false => Mode::Take,
            }
        } else if lent && value.val == "&mut"
            || !lent && self.changes_lent(n, looked, gives_place, cx)
            || !lent && Self::is_taken_over(n, looked, cx)
        {
            cx.path.push((Kind::Match, 0));
            let fine = self.writable(value, looked.spot.as_ref(), cx);
            cx.path.pop();
            if !fine {
                return None;
            }
            Mode::Change
        } else {
            let movable = looked.spot.as_ref().is_some_and(|s| {
                s.movable == Movable::Yes && s.var.is_none_or(|v| cx.holder(v, &s.path).is_none())
            });
            let takes = |arm: &Node| self.binds_owned(arm, ty, cx);
            if !lent && movable && !asks_for_elements && n.kids[1..].iter().any(takes) {
                Mode::Take
            } else {
                Mode::Look
            }
        };
        Some(Subject {
            ty,
            lender: (mode != Mode::Take).then_some(value),
            def,
            mode,
            is_lent_object: cx.is_lent_object(looked),
        })
    }

    /// The type that a pattern tells by itself, for the parameter of a lambda that has none
    /// written: `let value = |c| match c { 'I' => 1, _ => 0 };`
    fn told_by(&self, p: &Node, cx: &mut Cx<'_>) -> Option<Ty> {
        match p.kind {
            Kind::Char => return Some(Ty::Char),
            Kind::Str => return Some(Ty::String),
            Kind::Bool => return Some(Ty::Bool),
            Kind::OneOf => return p.kids.iter().find_map(|k| self.told_by(k, cx)),
            Kind::RangePattern => return self.told_by(&p.kids[0], cx),
            Kind::Pattern if ast::named(p).is_some() => {
                return self.told_by(ast::named(p)?.1, cx);
            }
            // How many parts there are is not told.
            Kind::Pattern if p.val == ast::PARTS => return None,
            Kind::Pattern if is_tuple(&p.val) => {
                let parts: Vec<Ty> = (p.kids.iter())
                    .map(|k| self.told_by(k, cx).unwrap_or_else(|| cx.fresh()))
                    .collect();
                return Ty::tuple(&parts);
            }
            Kind::Pattern => {}
            _ => return None,
        }
        let constant = self.sigs.find_constant(&p.val, cx.module);
        let owner = match (self.find_variant(&p.val, cx.module), constant) {
            (Some(Variant { at: None, .. }) | None, Some((_, constant))) => {
                return Some(constant.ty);
            }
            (Some(variant), _) => variant.owner,
            (None, None) => self
                .sigs
                .find_type(&p.val, cx.module)
                .filter(|_| !p.kids.is_empty())?,
        };
        let def = self.sigs.type_def(owner)?;
        let args: Vec<Ty> = def.generics.iter().map(|_| cx.fresh()).collect();
        let ty = Ty::with_args(owner, &args);
        // `Some(Point { x, .. })`
        if let Some((def, at, args)) = self.taken_apart(p, ty) {
            let types = def.types_inside(at, args);
            for (i, k) in ast::inner_patterns(p, &def.names_inside(at)) {
                if let (Some(slot), Some(told)) = (types.get(i), self.told_by(k, cx)) {
                    cx.unify(*slot, told);
                }
            }
        }
        Some(ty)
    }

    fn enum_of(&self, ty: Ty) -> Option<Enum<'s>> {
        let sigs = self.sigs;
        match ty {
            Ty::Named(name, args) => sigs
                .type_def(name)
                .filter(|d| d.is_enum)
                .map(|d| (name, d, args)),
            _ => None,
        }
    }

    /// What a pattern takes apart: a variant of an enum, or a struct by its fields.
    fn taken_apart(&self, p: &Node, ty: Ty) -> Option<(&'s TypeDef, usize, &'static [Ty])> {
        if let Some((_, def, args)) = self.enum_of(ty) {
            return Some((def, def.position(last_part(&p.val))?, args));
        }
        let Ty::Named(name, args) = ty else {
            return None;
        };
        let has_names = p.kids.first().is_some_and(|k| k.kind == Kind::FieldInit);
        let sigs = self.sigs;
        Some((sigs.type_def(name).filter(|_| has_names)?, 0, args))
    }

    /// Whether the arm binds something that has one owner at a time.
    fn binds_owned(&self, arm: &Node, ty: Ty, cx: &Cx<'_>) -> bool {
        ast::patterns(arm)
            .iter()
            .any(|p| self.takes_over(p, ty, cx))
    }

    /// The same for a pattern of a value of type `ty`.
    fn takes_over(&self, p: &Node, ty: Ty, cx: &Cx<'_>) -> bool {
        let ty = cx.resolve(ty);
        if p.val == "_" || !self.sigs.is_owned(ty) {
            return false;
        }
        match p.kind {
            Kind::Bind => return true,
            Kind::OneOf => return p.kids.iter().any(|k| self.takes_over(k, ty, cx)),
            Kind::Pattern => {}
            _ => return false,
        }
        if let Some((name, what)) = ast::named(p) {
            return self.takes_over(name, ty, cx) || self.takes_over(what, ty, cx);
        }
        if let Some(parts) = ty.tuple_parts().filter(|_| !p.kids.is_empty()) {
            let placed = ast::placed(&p.kids, parts.len()).unwrap_or_default();
            let mut both = placed.into_iter();
            return both.any(|(i, k)| self.takes_over(k, parts[i], cx));
        }
        let Some((def, at, args)) = self.taken_apart(p, ty) else {
            return self.is_new_name(p, cx);
        };
        let types = def.types_inside(at, args);
        ast::inner_patterns(p, &def.names_inside(at))
            .into_iter()
            .any(|(i, k)| types.get(i).is_some_and(|t| self.takes_over(k, *t, cx)))
    }

    /// Whether a pattern without values is a variable for the whole value.
    pub(super) fn is_new_name(&self, p: &Node, cx: &Cx<'_>) -> bool {
        p.kids.is_empty()
            && !p.val.contains([':', '.', '['])
            && !p.val.starts_with(char::is_uppercase)
            && self.find_variant(&p.val, cx.module).is_none()
            && self.sigs.find_constant(&p.val, cx.module).is_none()
    }

    fn view(&self, ty: Ty, mode: Mode) -> Ty {
        match mode {
            _ if matches!(ty, Ty::Ref(..)) => ty,
            Mode::Change if ty != Ty::Unit => Ty::Ref(ty.leak(), true),
            Mode::Look if self.sigs.is_owned(ty) => Ty::Ref(ty.leak(), false),
            _ => ty,
        }
    }

    /// Checks the patterns of an arm and declares what they bind. `taker` is set for an
    /// arm that takes the value apart. `lent` are the places the value was made of.
    fn arm<'a>(
        &mut self,
        arm: &'a Node,
        subject: &Subject<'s, 'a>,
        looked: &Looked,
        taker: Option<usize>,
        lent: &std::ops::Range<usize>,
        cx: &mut Cx<'a>,
    ) {
        let patterns = ast::patterns(arm);
        let first = cx.vars.len();
        for (i, p) in patterns.iter().enumerate() {
            cx.path.push((Kind::Arm, i));
            self.pattern(p, subject, cx);
            if patterns.len() > 1 {
                self.binds_nothing(p, cx);
            }
            cx.path.pop();
        }
        if let (Some(taker), [pattern]) = (taker, patterns) {
            for node in ast::binding(pattern) {
                if node.ty.get().is_some_and(|t| self.sigs.is_owned(t)) {
                    cx.found_by(taker, node);
                }
            }
            for var in first..cx.vars.len() {
                if cx.vars[var].ty.is_some_and(|t| self.sigs.is_owned(t)) {
                    cx.bound_by(taker, var);
                }
            }
        }
        let borrows = cx.vars[first..]
            .iter()
            .any(|v| matches!(v.ty, Some(Ty::Ref(..))));
        if !lent.is_empty() && borrows {
            let after = cx.lent.split_off(lent.end);
            let at = (cx.path.len(), 0);
            Self::hold_lent(lent.start, first, "the match around this", at, cx);
            cx.lent.extend(after);
            return;
        }
        let whole = looked.var_and_path();
        if let Some((var, _)) = whole {
            for bound in first..cx.vars.len() {
                cx.origins.insert(bound, vec![var]);
            }
        }
        let Some((var, path)) = whole.filter(|_| borrows || taker.is_some()) else {
            return;
        };
        let names = cx.vars[first..].iter().map(|v| v.name).collect();
        cx.held.push(Held {
            var,
            path: path.to_string(),
            mutable: subject.mode == Mode::Change,
            by: "the match around this".to_string(),
            taker,
            names: Some(names),
            depth: cx.path.len(),
            since: 0,
            cursor: None,
            is_part: false,
        });
    }

    /// Reports a variable in one of several patterns joined by `|`.
    fn binds_nothing(&mut self, p: &Node, cx: &mut Cx<'_>) {
        let names = |b: &&Node| match b.kind {
            Kind::Bind => names::all(&b.val).any(|n| n != "_"),
            _ => b.val != "_" && self.is_new_name(b, cx),
        };
        if ast::binding(p).iter().any(names) {
            let msg = "patterns joined by `|` cannot bind variables; write an arm for each";
            self.error(cx, "E0707", p, msg.to_string(), None);
        }
    }

    fn pattern<'a>(&mut self, p: &'a Node, subject: &Subject<'s, 'a>, cx: &mut Cx<'a>) {
        cx.note(p, subject.ty);
        match p.kind {
            Kind::Pattern if p.val == "_" => {}
            Kind::Pattern => {
                self.name_pattern(p, subject, cx);
                let nodes = ast::binding(p);
                let mut names: Vec<&str> = nodes.iter().flat_map(|b| names::all(&b.val)).collect();
                names.retain(|n| *n != "_");
                names.sort_unstable();
                if let Some(twice) = names.windows(2).find(|w| w[0] == w[1]) {
                    let msg = format!("`{}` is bound twice in one pattern", twice[0]);
                    self.error(cx, "E0103", p, msg, None);
                }
            }
            Kind::OneOf => {
                for (i, one) in p.kids.iter().enumerate() {
                    cx.path.push((Kind::OneOf, i));
                    self.pattern(one, subject, cx);
                    self.binds_nothing(one, cx);
                    cx.path.pop();
                }
            }
            Kind::RangePattern => {
                let is_number = subject.ty.is_whole() || subject.ty.is_wide();
                if !is_number && !matches!(subject.ty, Ty::Char | BIG) {
                    self.wrong_pattern(p, subject.ty, cx);
                    return;
                }
                let ends = (
                    number(&p.kids[0], subject.ty),
                    number(&p.kids[1], subject.ty),
                );
                match ends {
                    (Some(from), Some(to)) if from <= to => {}
                    _ => {
                        let msg = "this range holds no number".to_string();
                        self.error(cx, "E0706", p, msg, None);
                    }
                }
            }
            _ => {
                let fits = match p.kind {
                    Kind::Bool => subject.ty == Ty::Bool,
                    Kind::Str => subject.ty == Ty::String,
                    Kind::Char => {
                        subject.ty.is_whole() || matches!(subject.ty, Ty::Char | Ty::String)
                    }
                    _ => subject.ty.is_whole() || subject.ty.is_wide() || subject.ty == BIG,
                };
                if !fits {
                    self.wrong_pattern(p, subject.ty, cx);
                } else if p.kind == Kind::Int && number(p, subject.ty).is_none() {
                    let msg = format!("this number is out of range for {}", subject.ty.name());
                    self.error(cx, "E0003", p, msg, None);
                }
            }
        }
    }

    /// A pattern for part of what is matched: a variable, or another pattern.
    fn inner_pattern<'a>(
        &mut self,
        p: &'a Node,
        ty: Option<Ty>,
        whole: &Subject<'s, 'a>,
        cx: &mut Cx<'a>,
    ) {
        if p.kind == Kind::Bind {
            let ty = ty.map(|t| self.view(t, whole.mode));
            if let Some(ty) = ty {
                cx.note(p, ty);
            }
            self.bind(&p.val, ty, p, whole.source(), cx);
            return;
        }
        let Some(ty) = ty else {
            return;
        };
        // What was lent is looked into where it is.
        if let Ty::Ref(inner, mutable) = ty {
            let part = Subject {
                ty: *inner,
                def: self.enum_of(*inner),
                is_lent_object: false,
                mode: if mutable { Mode::Change } else { Mode::Look },
                ..*whole
            };
            self.pattern(p, &part, cx);
            return;
        }
        let ty = cx.matched_as(cx.resolve(ty), std::iter::once(p));
        let part = Subject {
            ty,
            def: self.enum_of(ty),
            is_lent_object: false,
            ..*whole
        };
        self.pattern(p, &part, cx);
    }

    fn wrong_pattern(&mut self, p: &Node, ty: Ty, cx: &Cx<'_>) {
        // `"a"` where the bytes of a string are matched.
        let is_character = ty.is_whole() || ty == Ty::Char;
        let fix = (p.kind == Kind::Str && is_character && p.val.chars().count() == 1).then(|| {
            let c = Node::new(Kind::Char, p.val.clone(), vec![]);
            self.swap(cx, p, &c, "write a character in single quotes".to_string())
        });
        let msg = format!("this pattern does not fit a value of type `{}`", ty.name());
        self.error(cx, "E0706", p, msg, fix);
    }

    fn other_variant(&mut self, p: &Node, owner: &str, ty: Ty, cx: &Cx<'_>) {
        let msg = format!(
            "this is a variant of `{owner}`, but the value is a `{}`",
            ty.name()
        );
        self.error(cx, "E0706", p, msg, None);
    }

    /// `[first, "b", rest @ ..]` for the elements of a list.
    fn list_pattern<'a>(&mut self, p: &'a Node, subject: &Subject<'s, 'a>, cx: &mut Cx<'a>) {
        let Some(elem) = subject.ty.element().map(|e| cx.resolve(e)) else {
            self.wrong_pattern(p, subject.ty, cx);
            return;
        };
        for (i, k) in p.kids.iter().enumerate() {
            cx.path.push((Kind::Pattern, i));
            match k.kids.first().filter(|_| k.val == ast::REST) {
                Some(_) if subject.mode == Mode::Change => {
                    let msg = "a part of a list cannot be changed under a name of its own; change the elements by their index".to_string();
                    self.error(cx, "E0403", k, msg, None);
                    let source = subject.source();
                    k.kids
                        .iter()
                        .for_each(|b| self.bind(&b.val, None, b, source, cx));
                }
                // The rest is a list of its own.
                Some(name) => {
                    let rest = Ty::Vec(elem.leak());
                    cx.note(name, rest);
                    let source = Source {
                        lender: None,
                        ..subject.source()
                    };
                    self.bind(&name.val, Some(rest), name, source, cx);
                }
                None if k.val == ast::REST => {}
                None => self.inner_pattern(k, Some(elem), subject, cx),
            }
            cx.path.pop();
        }
    }

    /// `name @ pattern`: a name for all of what the pattern looks into.
    fn named_pattern<'a>(
        &mut self,
        p: &Node,
        (name, what): (&'a Node, &'a Node),
        subject: &Subject<'s, 'a>,
        cx: &mut Cx<'a>,
    ) {
        let ty = self.view(subject.ty, subject.mode);
        cx.note(name, ty);
        if subject.is_lent_object {
            cx.note_object(Some(ty));
        }
        self.bind(&name.val, Some(ty), name, subject.source(), cx);
        let names_more = ast::binding(what).iter().any(|b| b.val != "_");
        if names_more && subject.mode == Mode::Take && self.sigs.is_owned(subject.ty) {
            let msg = format!(
                "`{}` takes the whole value over, so nothing inside of it can have a name too; look at the value with `match &value`, or take it apart in the arm",
                names::variable(&name.val).0
            );
            self.error(cx, "E0707", p, msg, None);
        }
        cx.path.push((Kind::Pattern, 1));
        self.inner_pattern(what, Some(subject.ty), subject, cx);
        cx.path.pop();
    }

    /// A pattern that is a name: a variant, a constant or a new variable.
    fn name_pattern<'a>(&mut self, p: &'a Node, subject: &Subject<'s, 'a>, cx: &mut Cx<'a>) {
        if p.val == ast::LIST {
            self.list_pattern(p, subject, cx);
            return;
        }
        if is_tuple(&p.val) && !p.kids.is_empty() {
            let parts = subject.ty.tuple_parts();
            let placed = parts.and_then(|t| ast::placed(&p.kids, t.len()));
            if placed.is_none() {
                self.wrong_pattern(p, subject.ty, cx);
            }
            for (at, k) in p.kids.iter().enumerate().filter(|(_, k)| !ast::is_rest(k)) {
                let place = (placed.iter().flatten()).find(|(_, own)| std::ptr::eq(*own, k));
                let ty = place.and_then(|(i, _)| parts?.get(*i));
                let ty = ty.map(|t| cx.resolve(*t));
                cx.path.push((Kind::Pattern, at));
                self.inner_pattern(k, ty, subject, cx);
                cx.path.pop();
            }
            return;
        }
        if let Some((name, what)) = ast::named(p) {
            self.named_pattern(p, (name, what), subject, cx);
            return;
        }
        if let (Ty::Named(name, args), None) = (subject.ty, subject.def) {
            let is_this = self.sigs.find_type(&p.val, cx.module) == Some(name);
            if let Some((def, ..)) = self.taken_apart(p, subject.ty).filter(|_| is_this) {
                cx.note_target(p, name, args);
                self.values_inside(p, subject, (def, 0, args), cx);
                return;
            }
        }
        if let Some(better) = foreign::variant(&p.val) {
            let mut renamed = p.clone();
            renamed.val = better.to_string();
            let fix = self.swap(cx, p, &renamed, format!("write `{better}`"));
            let msg = format!("unknown variant `{}`", p.val);
            self.error(cx, "E0104", p, msg, Some(fix));
            return;
        }
        let constant = self.sigs.find_constant(&p.val, cx.module);
        if let Some((owner, def, args)) = subject.def.filter(|_| constant.is_none()) {
            match self.find_variant(&p.val, cx.module) {
                Some(found) if found.owner == owner => {
                    let Some(at) = found.at else {
                        self.unknown_variant(p, owner, cx);
                        return;
                    };
                    self.variant_pattern(p, subject, (def, at, args), cx);
                    return;
                }
                Some(found) => {
                    self.other_variant(p, found.owner, subject.ty, cx);
                    return;
                }
                None => {}
            }
            // The name of a variant without the enum before it, or a slip.
            let close = suggest(&p.val, def.names());
            let is_sure = close.as_ref().is_none_or(|c| c.sure);
            if !self.is_new_name(p, cx) || close.is_some() || !p.kids.is_empty() {
                let known = def.position(last_part(&p.val)).is_some();
                let best = if known {
                    Some(last_part(&p.val).to_string())
                } else {
                    close.map(|c| c.name)
                };
                let full = |v: &str| match owner {
                    "option" | "result" => v.to_string(),
                    _ => format!("{owner}::{v}"),
                };
                let fix = best.map(|b| {
                    let mut renamed = p.clone();
                    renamed.val = full(&b);
                    let fix = self.swap(cx, p, &renamed, format!("write `{}`", full(&b)));
                    if known || is_sure {
                        fix
                    } else {
                        fix.guess()
                    }
                });
                let names: Vec<String> = def.names().map(full).collect();
                let msg = format!(
                    "unknown variant `{}`; there are {}",
                    p.val,
                    names.join(", ")
                );
                self.error(cx, "E0104", p, msg, fix);
                return;
            }
        }
        if let Some((full, c)) = constant {
            // A number that has no kind yet is of that of the constant.
            let is_open = matches!(cx.resolve(subject.ty), Ty::Unkinded(_));
            // A length is matched by a constant of the kinds it comes from and goes to.
            let is_same = is_open && cx.unify(subject.ty, c.ty)
                || c.ty == cx.resolve(subject.ty)
                || subject.ty == LEN && matches!(c.ty, Ty::I64 | U64);
            if !p.kids.is_empty() || !is_same {
                self.wrong_pattern(p, subject.ty, cx);
                return;
            }
            cx.note_target(p, &full, &[]);
            return;
        }
        if let Some(found) = self
            .find_variant(&p.val, cx.module)
            .filter(|f| f.at.is_some())
        {
            self.other_variant(p, found.owner, subject.ty, cx);
            return;
        }
        if !self.is_new_name(p, cx) || !p.kids.is_empty() {
            let variants = self.sigs.variant_names(cx.module);
            let mut names = self.sigs.constant_names(cx.module);
            names.extend(variants.iter().map(String::as_str));
            let fix = self.did_you_mean(cx, p, &p.val, names.into_iter(), str::to_string);
            let msg = format!("unknown constant or variant `{}`", p.val);
            self.error(cx, "E0104", p, msg, fix);
            return;
        }
        // Any other name is a variable that stands for the whole value.
        let ty = self.view(subject.ty, subject.mode);
        cx.note(p, ty);
        if subject.is_lent_object {
            cx.note_object(Some(ty));
        }
        self.bind(&p.val, Some(ty), p, subject.source(), cx);
    }

    fn variant_pattern<'a>(
        &mut self,
        p: &'a Node,
        subject: &Subject<'s, 'a>,
        (def, at, args): (&'s TypeDef, usize, &'static [Ty]),
        cx: &mut Cx<'a>,
    ) {
        let member = &def.members[at];
        let owner = match subject.ty {
            Ty::Named(name, _) => name,
            _ => return,
        };
        cx.note_target(p, &format!("{owner}::{}", member.name), args);
        // Without parentheses the values are left alone.
        let has_names = p.kids.first().is_some_and(|k| k.kind == Kind::FieldInit);
        if has_names {
            self.values_inside(p, subject, (def, at, args), cx);
            return;
        }
        let placed = ast::placed(&p.kids, member.slots.len());
        if placed.is_none() && !p.kids.is_empty() {
            let msg = format!(
                "`{}` holds {} value(s), the pattern names {}",
                p.val,
                member.slots.len(),
                p.kids.iter().filter(|k| !ast::is_rest(k)).count()
            );
            self.error(cx, "E0703", p, msg, None);
        }
        for (at, b) in p.kids.iter().enumerate().filter(|(_, k)| !ast::is_rest(k)) {
            let place = (placed.iter().flatten()).find(|(_, own)| std::ptr::eq(*own, b));
            let slot = place.and_then(|(i, _)| member.slots.get(*i));
            let ty = slot.map(|s| cx.resolve(self.sigs.filled(s.ty, &def.generics, args)));
            cx.path.push((Kind::Pattern, at));
            self.inner_pattern(b, ty, subject, cx);
            cx.path.pop();
        }
    }

    /// `{ name, other: pattern, .. }` after the name of a variant or a struct.
    fn values_inside<'a>(
        &mut self,
        p: &'a Node,
        subject: &Subject<'s, 'a>,
        (def, at, args): (&'s TypeDef, usize, &'static [Ty]),
        cx: &mut Cx<'a>,
    ) {
        let names = def.names_inside(at);
        let types = def.types_inside(at, args);
        let mut left: Vec<&str> = names.clone();
        for (i, f) in p.kids.iter().enumerate() {
            let Some(k) = f.kids.first() else {
                left.clear();
                continue;
            };
            let slot = names.iter().position(|n| *n == f.val);
            left.retain(|n| *n != f.val);
            cx.path.push((Kind::Pattern, i));
            if slot.is_none() {
                let known = names.iter().copied().filter(|n| !n.is_empty());
                let wrong = (f.val.as_str(), subject.def.map_or("", |d| d.0));
                let fix = self.member_you_mean(cx, f, wrong, known, str::to_string);
                let msg = format!(
                    "`{}` has no `{}`; it has {}",
                    p.val,
                    f.val,
                    names.join(", ")
                );
                self.error(cx, "E0512", f, msg, fix);
            }
            cx.path.push((Kind::FieldInit, 0));
            let ty = slot.map(|s| cx.resolve(types[s]));
            self.inner_pattern(k, ty, subject, cx);
            cx.path.pop();
            cx.path.pop();
        }
        if !left.is_empty() {
            let mut better = p.clone();
            better.kids.push(Node::new(Kind::FieldInit, "..", vec![]));
            let how = "leave the others out with `..`".to_string();
            let fix = self.swap(cx, p, &better, how);
            let msg = format!("this pattern does not say what `{}` is", left.join("`, `"));
            self.error(cx, "E0703", p, msg, Some(fix));
        }
    }

    /// Reports a `match` that some values fall through.
    fn all_cases(&mut self, n: &Node, ty: Ty, rows: &[Vec<Pat>], cx: &Cx<'_>) {
        let mut table = Table::new(self);
        let mut fix = None;
        let msg = match table.missing(rows, &[ty]) {
            Ok(None) => return,
            Err(TooInvolved) => {
                "this `match` has too many cases to see whether all are covered; end it with `_ => ..`"
                    .to_string()
            }
            Ok(Some(_)) => {
                // An array has as many elements as all patterns say, and its type does not.
                let mut of_arrays = Table::of_arrays(self);
                if matches!(of_arrays.missing(rows, &[ty]), Ok(None)) {
                    let new = |kind, val: &str, kids| Node::new(kind, val, kids);
                    let stop = new(Kind::Str, OTHER_LENGTH, vec![]);
                    let stop = new(Kind::Call, "panic", vec![stop]);
                    let any = new(Kind::Pattern, "_", vec![]);
                    let arm = vec![any, new(Kind::Block, "", vec![stop])];
                    let mut better = n.clone();
                    better.kids.push(new(Kind::Arm, "", arm));
                    let how = "say what happens with a list of another length".to_string();
                    fix = Some(self.swap(cx, n, &better, how));
                }
                let missing: Vec<String> = table
                    .all_missing(rows, ty)
                    .unwrap_or_default()
                    .iter()
                    .map(|m| format!("`{m}`"))
                    .collect();
                match missing.is_empty() {
                    true => "this `match` does not cover every other value, with `_ => ..`".to_string(),
                    false => format!("this `match` does not cover {}", missing.join(", ")),
                }
            }
        };
        self.error(cx, "E0704", n, msg, fix);
    }
}
