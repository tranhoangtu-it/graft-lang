//! `match`: what a pattern may be for the value it looks at, what it binds, and
//! whether the arms cover every case.

use std::collections::HashSet;

use crate::ast::{Kind, Node};
use crate::defs::{last_part, TypeDef};
use crate::names;
use crate::suggest::suggest;
use crate::types::Ty;

use super::binds::Source;
use super::context::{Cx, Held};
use super::places::{Looked, Movable};
use super::{foreign, Checker};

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

/// What a `match` has seen so far.
#[derive(Default)]
struct Covered {
    cases: HashSet<String>,
    all: bool,
}

/// What is matched.
struct Subject<'s, 'a> {
    ty: Ty,
    /// The expression, when what the arms bind is borrowed from it.
    lender: Option<&'a Node>,
    /// Its variants, for an enum, and the type arguments.
    def: Option<(&'static str, &'s TypeDef, &'static [Ty])>,
    mode: Mode,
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
        let looked = self.child(n, 0, cx, |c, x, cx| c.peel(x, None, cx));
        let Some(looked) = looked else {
            // The arms cannot be understood without the type; nothing after them is
            // known to be reached.
            cx.stop();
            return;
        };
        let Some(mut subject) = self.subject(n, &looked, cx) else {
            return;
        };
        let before = cx.flow.clone();
        let mut takes = subject.mode == Mode::Take && looked.spot.is_some();
        let mut after = before.clone();
        after.reachable = false;
        let mut covered = Covered::default();
        for i in 1..n.kids.len() {
            // An arm above may have made what the value is in one that only looks.
            let owner = looked.var().and_then(|v| cx.vars[v].ty);
            if takes && matches!(owner, Some(Ty::Ref(..))) {
                takes = false;
                subject.mode = Mode::Look;
                subject.lender = Some(&n.kids[0]);
            }
            // An arm that takes nothing leaves the value where it is.
            let gone = takes && self.binds_owned(&n.kids[i], subject.ty, subject.def, cx);
            cx.flow = before.clone();
            let taker = gone.then(|| cx.new_taker(&n.kids[0]));
            if gone {
                self.child(n, 0, cx, |c, x, cx| c.take(x, &looked, taker, cx));
            }
            let scope = cx.scope.len();
            for p in &n.kids[i].kids {
                self.byte_and_character(&n.kids[0], p, p, cx);
            }
            self.child(n, i, cx, |c, arm, cx| {
                let holds = c.arm(arm, &subject, &looked, taker, &mut covered, cx);
                let last = arm.kids.len() - 1;
                c.child(arm, last, cx, |c, b, cx| c.block_with(b, result, cx));
                if holds {
                    cx.held.pop();
                }
            });
            cx.scope.truncate(scope);
            after = after.join(cx.flow.clone());
        }
        cx.flow = after;
        self.all_cases(n, &subject, &covered, cx);
    }

    fn subject<'a>(
        &mut self,
        n: &'a Node,
        looked: &Looked,
        cx: &mut Cx<'a>,
    ) -> Option<Subject<'s, 'a>> {
        let sigs = self.sigs;
        let ty = cx.resolve(looked.ty);
        let def = match ty {
            Ty::Named(name, args) => sigs
                .type_def(name)
                .filter(|d| d.is_enum)
                .map(|d| (name, d, args)),
            _ => None,
        };
        let value = &n.kids[0];
        let supported = def.is_some()
            || ty.tuple_parts().is_some()
            || matches!(ty, Ty::I64 | Ty::Char | Ty::Bool | Ty::String);
        if !supported {
            let hint = match ty {
                Ty::F64 => "; compare numbers with a point by `if`",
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
            Mode::Take
        } else if lent && value.val == "&mut" || !lent && self.changes_lent(n, looked, cx) {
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
            let takes = |arm: &Node| self.binds_owned(arm, ty, def, cx);
            if !lent && movable && n.kids[1..].iter().any(takes) {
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
        })
    }

    /// Whether the arm binds something that has one owner at a time.
    fn binds_owned(
        &self,
        arm: &Node,
        ty: Ty,
        def: Option<(&'static str, &'s TypeDef, &'static [Ty])>,
        cx: &Cx<'_>,
    ) -> bool {
        for p in arm.kids.iter().filter(|p| p.kind == Kind::Pattern) {
            let variant = def.and_then(|(_, d, args)| {
                let at = d.position(last_part(&p.val))?;
                Some((&d.members[at], d, args))
            });
            let Some((member, d, args)) = variant else {
                let is_name = p.val != "_" && self.is_new_name(p, cx);
                if is_name && self.sigs.is_owned(ty) {
                    return true;
                }
                continue;
            };
            let owned = p.kids.iter().zip(&member.slots).any(|(b, s)| {
                b.val != "_"
                    && self
                        .sigs
                        .is_owned(cx.resolve(s.ty.subst(&d.generics, args)))
            });
            if owned {
                return true;
            }
        }
        false
    }

    /// Whether a pattern without values is a variable for the whole value.
    fn is_new_name(&self, p: &Node, cx: &Cx<'_>) -> bool {
        p.kids.is_empty()
            && !p.val.contains([':', '.'])
            && !p.val.starts_with(char::is_uppercase)
            && self.find_variant(&p.val, cx.module).is_none()
            && self.sigs.find_constant(&p.val, cx.module).is_none()
    }

    fn view(&self, ty: Ty, mode: Mode) -> Ty {
        match mode {
            Mode::Change if ty != Ty::Unit => Ty::Ref(ty.leak(), true),
            Mode::Look if self.sigs.is_owned(ty) => Ty::Ref(ty.leak(), false),
            _ => ty,
        }
    }

    /// Checks the patterns of an arm and declares what they bind. `taker` is set for an
    /// arm that takes the value apart. True when a `Held` was pushed for the arm.
    fn arm<'a>(
        &mut self,
        arm: &'a Node,
        subject: &Subject<'s, 'a>,
        looked: &Looked,
        taker: Option<usize>,
        covered: &mut Covered,
        cx: &mut Cx<'a>,
    ) -> bool {
        let count = arm.kids.len() - 1;
        let first = cx.vars.len();
        for i in 0..count {
            self.child(arm, i, cx, |c, p, cx| {
                c.pattern(p, subject, covered, cx);
                let binds = c.is_new_name(p, cx) && p.val != "_" || !p.kids.is_empty();
                if count > 1 && binds && p.kind == Kind::Pattern {
                    let msg = "patterns joined by `|` cannot bind variables; write an arm for each"
                        .to_string();
                    c.error(cx, "E0707", p, msg, None);
                }
            });
        }
        if let (Some(taker), [pattern, _]) = (taker, arm.kids.as_slice()) {
            let nodes = match pattern.kids.as_slice() {
                [] => std::slice::from_ref(pattern),
                nodes => nodes,
            };
            for node in nodes {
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
        let whole = looked.var_and_path();
        let Some((var, path)) = whole.filter(|_| borrows || taker.is_some()) else {
            return false;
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
        });
        true
    }

    fn pattern<'a>(
        &mut self,
        p: &'a Node,
        subject: &Subject<'s, 'a>,
        covered: &mut Covered,
        cx: &mut Cx<'a>,
    ) {
        cx.note(p, subject.ty);
        if covered.all {
            let msg = "this arm is never reached: the ones above cover every case".to_string();
            self.error(cx, "E0705", p, msg, None);
        }
        match p.kind {
            Kind::Pattern if p.val == "_" => covered.all = true,
            Kind::Pattern => {
                self.name_pattern(p, subject, covered, cx);
                let mut names: Vec<&str> = match p.kids.as_slice() {
                    [] => names::all(&p.val).collect(),
                    binds => binds.iter().flat_map(|b| names::all(&b.val)).collect(),
                };
                names.retain(|n| *n != "_");
                names.sort_unstable();
                if let Some(twice) = names.windows(2).find(|w| w[0] == w[1]) {
                    let msg = format!("`{}` is bound twice in one pattern", twice[0]);
                    self.error(cx, "E0103", p, msg, None);
                }
            }
            Kind::RangePattern => {
                if !matches!(subject.ty, Ty::I64 | Ty::Char) {
                    self.wrong_pattern(p, subject.ty, cx);
                    return;
                }
                let ends = (literal(&p.kids[0]), literal(&p.kids[1]));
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
                    Kind::Char => matches!(subject.ty, Ty::I64 | Ty::Char | Ty::String),
                    _ => subject.ty == Ty::I64,
                };
                if !fits {
                    self.wrong_pattern(p, subject.ty, cx);
                    return;
                }
                let key = match literal(p).filter(|_| subject.ty != Ty::String) {
                    Some(v) => v.to_string(),
                    None => p.val.clone(),
                };
                self.cover(p, key, covered, cx);
            }
        }
    }

    fn cover(&mut self, p: &Node, case: String, covered: &mut Covered, cx: &Cx<'_>) {
        if !covered.cases.insert(case) {
            let msg = "this case is covered by an arm above".to_string();
            self.error(cx, "E0705", p, msg, None);
        }
    }

    fn wrong_pattern(&mut self, p: &Node, ty: Ty, cx: &Cx<'_>) {
        // `"a"` where the bytes of a string are matched.
        let is_character = matches!(ty, Ty::I64 | Ty::Char);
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

    /// A pattern that is a name: a variant, a constant or a new variable.
    fn name_pattern<'a>(
        &mut self,
        p: &'a Node,
        subject: &Subject<'s, 'a>,
        covered: &mut Covered,
        cx: &mut Cx<'a>,
    ) {
        if let Some(better) = foreign::variant(&p.val) {
            let mut renamed = p.clone();
            renamed.val = better.to_string();
            let fix = self.swap(cx, p, &renamed, format!("write `{better}`"));
            let msg = format!("unknown variant `{}`", p.val);
            self.error(cx, "E0104", p, msg, Some(fix));
            return;
        }
        if let Some((owner, def, args)) = subject.def {
            match self.find_variant(&p.val, cx.module) {
                Some(found) if found.owner == owner => {
                    let Some(at) = found.at else {
                        self.unknown_variant(p, owner, cx);
                        return;
                    };
                    self.variant_pattern(p, subject, (def, at, args), covered, cx);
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
        if let Some((full, c)) = self.sigs.find_constant(&p.val, cx.module) {
            if !p.kids.is_empty() || c.ty != subject.ty {
                self.wrong_pattern(p, subject.ty, cx);
                return;
            }
            cx.note_target(p, &full, &[]);
            self.cover(p, format!("const {full}"), covered, cx);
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
        covered.all = true;
        let ty = self.view(subject.ty, subject.mode);
        cx.note(p, ty);
        self.bind(&p.val, Some(ty), p, subject.source(), cx);
    }

    fn variant_pattern<'a>(
        &mut self,
        p: &'a Node,
        subject: &Subject<'s, 'a>,
        (def, at, args): (&'s TypeDef, usize, &'static [Ty]),
        covered: &mut Covered,
        cx: &mut Cx<'a>,
    ) {
        let member = &def.members[at];
        let owner = match subject.ty {
            Ty::Named(name, _) => name,
            _ => return,
        };
        cx.note_target(p, &format!("{owner}::{}", member.name), args);
        self.cover(p, member.name.clone(), covered, cx);
        // Without parentheses the values are left alone.
        if p.kids.len() != member.slots.len() && !p.kids.is_empty() {
            let msg = format!(
                "`{}` holds {} value(s), the pattern names {}",
                p.val,
                member.slots.len(),
                p.kids.len()
            );
            self.error(cx, "E0703", p, msg, None);
        }
        for (i, b) in p.kids.iter().enumerate() {
            let slot = member.slots.get(i);
            let ty = slot.map(|s| {
                let ty = cx.resolve(s.ty.subst(&def.generics, args));
                self.view(ty, subject.mode)
            });
            if let Some(ty) = ty {
                cx.note(b, ty);
            }
            cx.path.push((Kind::Pattern, i));
            self.bind(&b.val, ty, b, subject.source(), cx);
            cx.path.pop();
        }
    }

    fn all_cases(&mut self, n: &Node, subject: &Subject<'_, '_>, covered: &Covered, cx: &Cx<'_>) {
        if covered.all {
            return;
        }
        let missing: Vec<String> = match (subject.def, subject.ty) {
            (Some((owner, def, _)), _) => def
                .names()
                .filter(|v| !covered.cases.contains(*v))
                .map(|v| match owner {
                    "option" | "result" => format!("`{v}`"),
                    _ => format!("`{owner}::{v}`"),
                })
                .collect(),
            (None, Ty::Bool) => ["true", "false"]
                .iter()
                .filter(|v| !covered.cases.contains(**v))
                .map(|v| format!("`{v}`"))
                .collect(),
            _ => vec!["every other value, with `_ => ..`".to_string()],
        };
        if !missing.is_empty() {
            let msg = format!("this `match` does not cover {}", missing.join(", "));
            self.error(cx, "E0704", n, msg, None);
        }
    }
}
