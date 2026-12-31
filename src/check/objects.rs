//! Traits: what they ask for, whether a type has it, and values that become a `dyn Shape`
//! where one is called for.

use crate::ast::{type_params, Kind, Node};
use crate::defs::{last_part, written_bound, FnSig};
use crate::diag::Fix;
use crate::parser::{number_of, number_type, CONST};
use crate::patch::PatchOp;
use crate::projected::{following, follows, plain, plain_trait, what_is_said};
use crate::streams::{is_of_streams, BUF_READ, READ, WRITE};
use crate::suggest::closest;
use crate::traits::{ANY, NUMERIC, SELF};
use crate::types::{Ty, BUILTIN_TYPES, ERROR};

use super::context::{Cx, Promise};
use super::types::Position;
use super::Checker;

/// The functions of a type of the program that operators call.
const CALCULATING: [&str; 6] = ["add", "sub", "mul", "div", "rem", "neg"];

/// Why a type does not have a trait.
struct Lack {
    code: &'static str,
    msg: String,
    fix: Option<Fix>,
}

impl Lack {
    fn new(msg: String) -> Lack {
        Lack {
            code: "E0514",
            msg,
            fix: None,
        }
    }
}

/// `A`, `A and B` or `A, B and C`, each in backticks.
fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => format!("`{one}`"),
        [before @ .., last] => format!("`{}` and `{last}`", before.join("`, `")),
    }
}

/// Whether a text is a `String` in Rust and no `&str`, as far as it can be seen.
fn is_own_text(n: &Node, cx: &Cx<'_>) -> bool {
    match n.kind {
        Kind::Call => {
            const MAKES: [&str; 12] = [
                "to_string",
                "clone",
                "format",
                "concat",
                "join",
                "replace",
                "repeat",
                "to_upper",
                "to_lower",
                "to_uppercase",
                "to_lowercase",
                "read_input",
            ];
            let name = n.val.trim_start_matches('.');
            MAKES.contains(&last_part(name))
        }
        // `a + "b"`, and `String::new()`
        Kind::Binary => n.val == "+",
        Kind::Str => n.val.is_empty(),
        Kind::Var => {
            let Some(var) = cx.lookup(&n.val) else {
                return false;
            };
            match cx.vars[var].decl {
                Some(decl) if matches!(decl.kind, Kind::Let | Kind::LetMut) => {
                    decl.kids[0].val == "string" || is_own_text(&decl.kids[1], cx)
                }
                _ => {
                    let params = cx.f.kids.first().filter(|p| p.kind == Kind::Params);
                    let mut params = params.into_iter().flat_map(|p| &p.kids);
                    params.any(|p| p.val == n.val && p.kids[0].val == "string")
                }
            }
        }
        _ => false,
    }
}

/// Whether a whole number, or a list of them, is written so that nothing says of what kind it
/// is. In Rust it is an `i32` then, unless something later says otherwise.
fn is_open_number(n: &Node, cx: &Cx<'_>) -> bool {
    match n.kind {
        Kind::Int => true,
        Kind::Ref | Kind::Unary | Kind::ArrayRepeat => is_open_number(&n.kids[0], cx),
        Kind::Binary | Kind::ArrayLit => {
            !n.kids.is_empty() && n.kids.iter().all(|k| is_open_number(k, cx))
        }
        Kind::Var => {
            let decl = cx.lookup(&n.val).and_then(|v| cx.vars[v].decl);
            let is_let =
                |d: &&Node| matches!(d.kind, Kind::Let | Kind::LetMut) && d.kids[0].val == "_";
            decl.filter(is_let)
                .is_some_and(|d| is_open_number(&d.kids[1], cx))
        }
        _ => false,
    }
}

impl Checker<'_> {
    // ---- declarations -----------------------------------------------------

    /// The traits that the type parameters of an item have to have.
    pub(super) fn check_bounds(&mut self, item: &Node, cx: &mut Cx<'_>) {
        let at = item.kids.len().saturating_sub(1);
        for (i, param) in type_params(item).iter().enumerate() {
            for (k, bound) in param.kids.iter().enumerate() {
                cx.path = vec![(item.kind, at), (Kind::Generics, i), (Kind::TypeParam, k)];
                self.check_bound(bound, cx);
            }
        }
    }

    /// The name of a trait after a `:`.
    fn check_bound(&mut self, n: &Node, cx: &Cx<'_>) {
        let of = self
            .sigs
            .resolve_type(written_bound(n), cx.module, &cx.generics);
        if self.trait_exists(n, of, cx) {
            if let Ty::Dyn(_, args) = of {
                for arg in args {
                    self.names_exist(n, *arg, cx);
                }
            }
        }
    }

    /// Whether the trait of a `dyn` or a bound is declared and has the right number of type
    /// arguments.
    pub(super) fn trait_exists(&mut self, n: &Node, of: Ty, cx: &Cx<'_>) -> bool {
        let Ty::Dyn(name, args) = of else {
            return true;
        };
        if number_type(of).is_some() || of == NUMERIC {
            return true;
        }
        if let Some(def) = self.sigs.trait_def(name) {
            let takes = def.generics.len();
            let given = plain(args).len();
            if takes != given {
                let msg = format!("trait `{name}` takes {takes} type argument(s), found {given}");
                self.error(cx, "E0505", n, msg, None);
                return false;
            }
            return true;
        }
        let is_type =
            BUILTIN_TYPES.contains(&name) || self.sigs.find_type(name, cx.module).is_some();
        let known: Vec<&str> = self.sigs.trait_names(cx.module);
        let near = closest(name, &known).map(|near| near.name);
        let hint = match near {
            _ if is_type => format!("; `{name}` is a type and stands without `dyn`"),
            Some(near) => format!("; did you mean `{near}`?"),
            None => self.no_module(name),
        };
        let msg = format!("unknown trait `{name}`{hint}");
        self.error(cx, "E0504", n, msg, None);
        false
    }

    /// A trait: names that are used once and types that exist.
    pub(super) fn check_trait(&mut self, item: &Node) {
        self.check_generics(item);
        let mut cx = Cx::new(item, self.sigs);
        for (i, bound) in item.kids[0].kids.iter().enumerate() {
            cx.path = vec![(Kind::Trait, 0), (Kind::Bounds, i)];
            self.check_bound(bound, &cx);
        }
        let own = cx.generics.len();
        for (i, m) in item.kids.iter().enumerate().skip(1) {
            cx.path = vec![(Kind::Trait, i)];
            let before = item.kids[1..i].iter();
            if m.kind != Kind::Generics && before.clone().any(|o| o.val == m.val) {
                let msg = format!("`{}` is declared twice in `{}`", m.val, item.val);
                self.error(&cx, "E0501", m, msg, None);
            }
            if m.kind != Kind::Fn {
                continue;
            }
            cx.generics.truncate(own);
            cx.generics.extend(crate::defs::generic_names(m));
            let check = |c: &mut Self, t: &Node, at: Position| {
                // What each type says about itself, as in `Self::Item`.
                if !t.val.contains("Self::") {
                    c.check_type(t, at, &cx);
                }
            };
            for p in &m.kids[0].kids {
                check(self, &p.kids[0], Position::Parameter);
            }
            check(self, &m.kids[1], Position::Result);
        }
    }

    // ---- values that become an object -------------------------------------

    /// Whether the value `n` of type `got` can go where a `want` is called for, as in
    /// `Cx::takes`. One of any type that has the trait becomes a `dyn`. True also when that
    /// it cannot was reported.
    pub(super) fn goes_into<'a>(
        &mut self,
        n: &'a Node,
        want: Ty,
        got: Ty,
        cx: &mut Cx<'a>,
    ) -> bool {
        if let Some(fix) = self.made_large(cx, n, want, got) {
            let msg =
                "`usize::MAX` has no room among numbers that were taken for `i64`".to_string();
            self.error(cx, "E0201", n, msg, Some(fix));
            return true;
        }
        if cx.takes(n, want, got) {
            return true;
        }
        let (want, got) = (cx.resolve(want), cx.resolve(got));
        let is_function = matches!(got, Ty::Fn(..)) && self.sigs.has_functions_for(want);
        let is_value = is_function
            || !matches!(
                got,
                Ty::Unit | Ty::Fn(..) | Ty::Arr(..) | Ty::Slice(..) | Ty::Ref(..)
            );
        if let Some((value, of)) = got.leads_as(want) {
            if let Err(lack) = self.has_trait(value, of, cx) {
                self.error(cx, lack.code, n, lack.msg, lack.fix);
            }
            return true;
        }
        if !matches!(want, Ty::Dyn(..)) || !is_value {
            return false;
        }
        if let Some(lock) = self.sigs.stays_in_thread(got) {
            let msg = format!(
                "a `{}` stays in the thread that made it, which nobody could see of a `{}`; keep the `Arc` with the lock in it",
                lock.name(),
                want.name()
            );
            self.error(cx, "E0408", n, msg, None);
            return true;
        }
        if let Ty::Dyn(..) = got {
            // One of a trait that builds on another becomes one of that.
            if self.sigs.widened(got).contains(&want) {
                return true;
            }
            let msg = format!("a `{}` does not become a `{}`", got.name(), want.name());
            self.error(cx, "E0514", n, msg, None);
            return true;
        }
        if want == ANY && !self.can_be_asked(n, got, cx) {
            return true;
        }
        let first = self
            .sigs
            .dispatched(want)
            .first()
            .map(|(_, m)| m.name.clone());
        if first.is_some_and(|f| !self.is_kind_known(n, got, &f, cx)) {
            return true;
        }
        let got = cx.resolve(got);
        let is_place = |n: &Node| matches!(n.kind, Kind::Var | Kind::Field);
        let goes_on = n.kind == Kind::Ref && n.val == "&mut" && is_place(&n.kids[0]);
        if matches!((want, got), (READ | BUF_READ, Ty::Vec(_))) && !goes_on {
            // `Box::new(&data[..])` as a `Box<dyn BufRead>`, or lent as a `&mut dyn Read`
            let inner = if n.kind == Kind::Ref { &n.kids[0] } else { n };
            let cursor = Node::new(Kind::Call, "Cursor::new", vec![inner.clone()]);
            let better = match n.kind {
                Kind::Ref => Node::new(Kind::Ref, "&mut", vec![cursor]),
                _ => cursor,
            };
            let fix = self.swap(cx, n, &better, "read them with a `Cursor`".to_string());
            let msg = "bytes are read with a `Cursor`".to_string();
            self.error(cx, "E0405", n, msg, Some(fix));
            return true;
        }
        if let Err(lack) = self.has_trait(got, want, cx) {
            self.error(cx, lack.code, n, lack.msg, lack.fix);
        }
        true
    }

    /// Whether it is known here what a value that becomes a `dyn Any` is in Rust, where a `&str`
    /// is no `String` and a number without a kind an `i32`.
    fn can_be_asked(&mut self, n: &Node, got: Ty, cx: &mut Cx<'_>) -> bool {
        let value = if n.kind == Kind::Ref { &n.kids[0] } else { n };
        let msg = match got {
            ERROR => {
                "what an error was made of can be looked at, with `downcast_ref`, and not be changed; make another error, or keep the errors in an `enum`"
            }
            Ty::String if !is_own_text(value, cx) => {
                "a `&str` and a `String` are of one type here, and in Rust it matters which one this is; make a `String` of it, `text.to_string()`, and ask for that"
            }
            _ => {
                let i32 = super::rust_kinds::I32;
                let is_open = |t: Ty| matches!(t, Ty::Unkinded(_));
                let is_held = |cx: &Cx<'_>| {
                    let mut held = cx.vars.iter().filter_map(|v| v.ty);
                    held.any(|t| cx.resolve(t).any(&mut |t| is_open(t) && got.any(&mut |g| g == t)))
                };
                let has_open = got.any(&mut |t| is_open(t));
                if has_open && !is_held(cx) {
                    let kinded = got.map(&mut |t| is_open(t).then_some(i32));
                    cx.unify(got, kinded);
                    return true;
                }
                if !has_open && !(got.any(&mut |t| t == Ty::I64) && is_open_number(value, cx)) {
                    return true;
                }
                "of which kind this number is decides what a `dyn Any` is; say it where it gets a name, as in `let n: i32 = 5;`"
            }
        };
        self.error(cx, "E0210", n, msg.to_string(), None);
        false
    }

    /// Whether a type has the trait `of`, or what it lacks.
    fn has_trait(&mut self, ty: Ty, of: Ty, cx: &mut Cx<'_>) -> Result<(), Lack> {
        let ty = cx.resolve(ty);
        if number_type(of).is_some() && !matches!(ty, Ty::Infer(_) | Ty::Param(_)) {
            let msg = || Lack::new(format!("a number stands here, not `{}`", ty.name()));
            return number_of(ty).map(|_| ()).ok_or_else(msg);
        }
        if of == NUMERIC && !matches!(ty, Ty::Infer(_) | Ty::Param(_)) {
            let msg = || {
                Lack::new(format!(
                    "a function that calculates with values of any type takes numbers and types with functions such as `add`, not `{}`",
                    ty.name()
                ))
            };
            // A type of the program that has functions for operators can be calculated with too.
            let has = |f: &&str| self.sigs.has_own(ty, f);
            let is_own = matches!(ty, Ty::Named(name, _) if !BUILTIN_TYPES.contains(&name));
            let is_number = ty.is_whole() || ty.has_point() || ty.is_wide();
            if is_own {
                self.implied
                    .extend(CALCULATING.iter().map(|f| f.to_string()));
            }
            let is_fine = is_number || is_own && CALCULATING.iter().any(has);
            return is_fine.then_some(()).ok_or_else(msg);
        }
        let known: Vec<Ty> = match ty {
            Ty::Infer(_) => return Ok(()),
            Ty::Dyn(..) => vec![ty],
            Ty::Param(_) => {
                let all = cx.bounds.iter().filter(|(param, _)| *param == ty);
                all.map(|(_, of)| *of).collect()
            }
            _ => return self.has_functions(ty, of, cx),
        };
        let mut known = known.into_iter().flat_map(|t| self.sigs.lineage(t));
        // Every type has those.
        let is_it = |t: Ty, cx: &mut Cx<'_>| cx.unify(plain_trait(t), plain_trait(of));
        let has_every = matches!(of, Ty::Dyn("Display" | "Debug", _) | ANY);
        if known.any(|t| is_it(t, cx)) || has_every {
            return Ok(());
        }
        let Ty::Dyn(name, _) = of else {
            return Ok(());
        };
        let name = last_part(name);
        Err(Lack::new(match ty {
            Ty::Param(p) => format!(
                "nothing says that `{p}` has the trait `{name}`; write `{p}: {name}` where the type parameter is declared"
            ),
            _ => format!("a `{}` does not have the trait `{name}`", ty.name()),
        }))
    }

    /// Whether the functions that belong to a type are those the trait asks for.
    fn has_functions(&mut self, ty: Ty, of: Ty, cx: &mut Cx<'_>) -> Result<(), Lack> {
        // One that is written for every type can ask for the very trait it is for.
        if self.asking.contains(&(ty, of)) {
            let msg = format!("a `{}` does not have the trait `{}`", ty.name(), of.name());
            return Err(Lack::new(msg.replace("`dyn ", "`")));
        }
        self.asking.push((ty, of));
        let found = self.functions_of_trait(ty, of, cx);
        self.asking.pop();
        found
    }

    fn functions_of_trait(&mut self, ty: Ty, of: Ty, cx: &mut Cx<'_>) -> Result<(), Lack> {
        let sigs = self.sigs;
        for part in sigs.lineage(of) {
            if part == NUMERIC {
                self.has_trait(ty, NUMERIC, cx)?;
            }
            let Ty::Dyn(owner, args) = part else {
                continue;
            };
            let Some(def) = sigs.trait_def(owner) else {
                continue;
            };
            let name = last_part(owner);
            let missing = def.consts.iter().find(|(c, _)| {
                let own = sigs.for_trait(ty, part, c).or_else(|| sigs.own_name(ty, c));
                let is_static = |full: &str| sigs.function(full).is_some_and(|f| f.is_static);
                own.is_none_or(|full| sigs.constant(&full).is_none() && !is_static(&full))
            });
            if let Some((c, _)) = missing {
                return Err(Lack::new(format!(
                    "`{0}` does not have the trait `{name}`: it has no constant `{c}`; write it in `impl {name} for {0} {{ .. }}`",
                    ty.name()
                )));
            }
            // What depends on them has to be looked at again when one of them changes.
            self.implied
                .extend(def.methods.iter().map(|m| m.name.clone()));
            let own = |m: &str| sigs.function_by(ty, part, m);
            let missing = def.methods.iter().filter(|m| own(&m.name).is_none());
            let missing: Vec<&str> = missing.map(|m| m.name.as_str()).collect();
            if !missing.is_empty() && is_of_streams(owner) {
                return Err(Lack::new(sigs.no_stream(ty, of)));
            }
            if !missing.is_empty() {
                return Err(Lack::new(format!(
                    "`{0}` does not have the trait `{name}`: it has no {1}; write it in `impl {name} for {0} {{ .. }}`",
                    ty.name(),
                    listed(&missing)
                )));
            }
            // `T: Shape<Unit = Meters>`
            for (own, is) in args.iter().filter_map(|a| what_is_said(*a)) {
                let has = sigs.filled(following(ty, own), &[], &[]);
                if !cx.unify(is, has) {
                    return Err(Lack::new(format!(
                        "`{own}` of the trait `{name}` is `{}` for `{}`, and here it has to be `{}`",
                        has.name(),
                        ty.name(),
                        cx.resolve(is).name()
                    )));
                }
            }
            // What a type parameter of the trait is one function says, and another needs to know:
            // `fn insert(&mut self, x: E)` before `fn get(&self, id: E::Id)`.
            let again = args.iter().any(|t| cx.resolve(*t).is_open());
            let first = def.methods.iter().filter(|_| again);
            for (m, is_first) in first
                .map(|m| (m, true))
                .chain(def.methods.iter().map(|m| (m, false)))
            {
                let Some((full, has)) = own(&m.name) else {
                    continue;
                };
                let of_type: Vec<Ty> = has.generics.iter().map(|_| cx.fresh()).collect();
                let mut asked = vec![ty];
                asked.extend(plain(args));
                asked.extend(m.sig.generics.iter().skip(asked.len()).map(|_| cx.fresh()));
                let fill = |t: &Ty| t.subst(&has.generics, &of_type);
                // What `Self::Out` is, the function itself says.
                let want = |t: &Ty, cx: &Cx<'_>| {
                    let asked: Vec<Ty> = asked.iter().map(|t| cx.resolve(*t)).collect();
                    sigs.filled(*t, &m.sig.generics, &asked)
                };
                let is_unknown = |t: Ty| {
                    t.any(&mut |t| matches!(t, Ty::Named(name, [Ty::Infer(_)]) if follows(name)))
                };
                let mut types = m.sig.params.iter().chain([&m.sig.ret]);
                let mut given = has.params.iter().chain([&has.ret]);
                let fits = has.params.len() == m.sig.params.len()
                    && types.all(|t| {
                        given.next().is_some_and(|g| {
                            let has = sigs.filled(cx.resolve(fill(g)), &[], &[]);
                            let want = want(t, cx);
                            is_unknown(want) || cx.unify(want, has)
                        })
                    });
                if !fits {
                    let written = |params: &[Ty], ret: Ty| Ty::Fn(Ty::leak_all(params), ret.leak());
                    let asked: Vec<Ty> = m.sig.params.iter().map(|t| want(t, cx)).collect();
                    return Err(Lack::new(format!(
                        "`{full}` is a `{}`, and the trait `{name}` asks for a `{}`",
                        written(&has.params, has.ret).name(),
                        written(&asked, want(&m.sig.ret, cx)).name()
                    )));
                }
                if is_first {
                    continue;
                }
                let missing = has.effects.iter().find(|e| !m.sig.effects.contains(e));
                if let Some(effect) = missing {
                    return Err(self.lacks_effect(owner, m.at, &m.sig.effects, &full, effect));
                }
                for (i, bound) in &has.bounds {
                    let of = bound.subst(&has.generics, &of_type);
                    self.has_trait(of_type[*i], of, cx)?;
                }
            }
        }
        Ok(())
    }

    /// Whoever calls the function by its trait has to know what it does.
    fn lacks_effect(
        &self,
        owner: &str,
        at: usize,
        has: &[String],
        function: &str,
        effect: &str,
    ) -> Lack {
        let effects = |names: &[String]| {
            let all = names
                .iter()
                .map(|e| Node::new(Kind::Effect, e.as_str(), vec![]));
            Node::new(Kind::Effects, "", all.collect())
        };
        let mut all = has.to_vec();
        all.push(effect.to_string());
        let name = last_part(function);
        let what = format!("declare effect `{effect}` on `{name}` of the trait");
        let op = PatchOp::replace(
            format!("{owner}/{at}/effects"),
            effects(has).hash(),
            format!("uses {}", all.join(", ")),
        );
        Lack {
            code: "E0301",
            msg: format!(
                "`{function}` has effect `{effect}`, but `{name}` of the trait `{}` does not declare it",
                last_part(owner)
            ),
            fix: Some(Fix::new(what, op)),
        }
    }

    // ---- calls ------------------------------------------------------------

    /// What a call of a function of a trait says about its type arguments `args`, of which the
    /// first is the type that has the trait. False when it cannot be called on that.
    pub(super) fn of_trait<'a>(
        &mut self,
        n: &'a Node,
        name: &str,
        full: &str,
        of: Option<(Ty, Ty)>,
        args: &[Ty],
        cx: &mut Cx<'a>,
    ) -> bool {
        let Some((def, method)) = self.sigs.trait_function(full) else {
            return true;
        };
        let count = def.generics.len();
        let owner = full.rsplit_once("::").map_or(full, |(owner, _)| owner);
        let Some((ty, of)) = of else {
            // `Shape::area(&circle)`
            let of = Ty::Dyn(
                crate::types::intern(owner),
                Ty::leak_all(&args[1..1 + count]),
            );
            self.promise(args[0], of, n, cx);
            return true;
        };
        if let (Ty::Dyn(..), Some(why)) = (ty, method.needs_type(count)) {
            let msg = format!(
                "`{name}` {why}, so it cannot be called on a `{}`, whose type is not known; only a function that takes `&self`, `&mut self` or `self` and otherwise types that are written out can",
                ty.name()
            );
            self.error(cx, "E0515", n, msg, None);
            return false;
        }
        cx.unify(args[0], ty);
        if let Ty::Dyn(_, given) = of {
            for (arg, given) in args[1..].iter().zip(given) {
                cx.unify(*arg, *given);
            }
        }
        true
    }

    /// The types of a function with a `dyn` for each type parameter that has to have a trait:
    /// its functions can do something with a value which `T` alone does not tell, such as to
    /// keep a lambda in it. `None` for a call without a lambda or without such a parameter.
    pub(super) fn as_objects(
        &self,
        sig: &FnSig,
        of: Option<(Ty, Ty)>,
        n: &Node,
        cx: &Cx<'_>,
    ) -> Option<(Vec<Ty>, Ty)> {
        let has_lambda = n.kids.iter().any(|k| cx.is_lambda(k));
        if !has_lambda || sig.bounds.is_empty() && of.is_none() {
            return None;
        }
        let fill = |ty: &Ty| {
            ty.map(&mut |t| {
                let Ty::Param(name) = t else {
                    return None;
                };
                let own = of.filter(|_| name == SELF).map(|(_, of)| of);
                let bound = sig.bounds.iter().find(|(i, _)| sig.generics[*i] == name);
                own.or(bound.map(|(_, of)| *of))
            })
        };
        Some((sig.params.iter().map(fill).collect(), fill(&sig.ret)))
    }

    /// Reports values that are to be compared although nobody knows their type.
    pub(super) fn comparable(&mut self, n: &Node, ty: Ty, cx: &Cx<'_>) -> bool {
        if ty.is_scalar() || ty == Ty::String {
            return true;
        }
        let Some(object) = self.sigs.has_object(ty) else {
            return true;
        };
        let has_own = self.sigs.has_own(object, "eq");
        if !has_own {
            let msg = format!(
                "a `{}` cannot be compared, since the types of two can differ; compare what a function of the trait gives",
                object.name()
            );
            self.error(cx, "E0201", n, msg, None);
        }
        has_own
    }

    /// Reports a value that is to be written out and has something inside whose trait does not
    /// say how.
    pub(super) fn can_be_shown(&mut self, n: &Node, ty: Ty, cx: &Cx<'_>) -> bool {
        let msg = match self.sigs.unwritten(ty) {
            Some(Ty::Dyn(name, _)) => {
                let name = last_part(name);
                format!("a `dyn {name}` cannot be printed, since its trait does not say so; declare `trait {name}: Display` or `trait {name}: Debug`")
            }
            Some(_) => "`{:?}` of a `PhantomData` writes the whole path of a type, which a program here does not know; write an `impl fmt::Debug` for the type that has it, or print its other fields".to_string(),
            None => return true,
        };
        self.error(cx, "E0207", n, msg, None);
        false
    }

    /// Reports that something else would come to lie where a value of a known type is.
    pub(super) fn no_other_object(&mut self, n: &Node, cx: &Cx<'_>) {
        let msg = "a `&mut dyn` can stand for a value of a type that whoever lent it knows, so none of another type can take its place; give the new one back, or keep it in a struct or an `option` and change that";
        self.error(cx, "E0406", n, msg.to_string(), None);
    }

    // ---- types written at a call ------------------------------------------

    /// The types between `<` and `>` of `make::<Dog>()`. `_` leaves one open.
    pub(super) fn written_types(&mut self, n: &Node, text: &str, cx: &mut Cx<'_>) -> Vec<Ty> {
        let written = match Ty::parse(&format!("written<{text}>")) {
            Some(Ty::Named(_, all)) => all,
            _ => &[],
        };
        let mut types = Vec::with_capacity(written.len());
        for ty in written {
            let ty = self.sigs.resolve_type(*ty, cx.module, &cx.generics);
            let ty = ty.map(&mut |t| matches!(t, Ty::Named("_", _)).then(|| cx.fresh()));
            if !self.names_exist(n, ty, cx) {
                return Vec::new();
            }
            types.push(ty);
        }
        types
    }

    /// Makes the written types those of the type parameters `args` of the function `name`.
    pub(super) fn take_types(
        &mut self,
        n: &Node,
        name: &str,
        written: &[Ty],
        args: &[Ty],
        cx: &mut Cx<'_>,
    ) -> bool {
        // `F: Fn(i64)` says what `F` is and is no parameter here; Rust has `_` for it.
        let known = written.iter().filter(|t| !matches!(t, Ty::Infer(_)));
        let known: Vec<Ty> = match written.len() == args.len() {
            true => written.to_vec(),
            false => known.copied().collect(),
        };
        if known.len() > args.len() {
            let msg = format!(
                "`{name}` takes {} type argument(s), found {}",
                args.len(),
                known.len()
            );
            self.error(cx, "E0505", n, msg, None);
            return false;
        }
        for (arg, ty) in args.iter().zip(known) {
            cx.unify(*arg, ty);
        }
        true
    }

    // ---- type parameters --------------------------------------------------

    /// The function called `name` that a value has by the trait of its `dyn` or of its type
    /// parameter: the full name, and the trait with its type arguments.
    pub(super) fn function_by_trait(
        &self,
        ty: Ty,
        name: &str,
        cx: &Cx<'_>,
    ) -> Option<(String, Ty)> {
        let find = |of: Ty| {
            let (of, method) = self.sigs.method_of(of, name)?;
            let Ty::Dyn(owner, _) = of else {
                return None;
            };
            Some((format!("{owner}::{}", method.name), of))
        };
        match ty {
            Ty::Dyn(..) => find(ty),
            Ty::Param(_) => {
                let mut all = cx.bounds.iter().filter(|(param, _)| *param == ty);
                all.find_map(|(_, of)| find(*of))
            }
            _ => None,
        }
    }

    /// Whether it is a type parameter that stands for one of the types of numbers.
    pub(super) fn is_numeric(ty: Ty, cx: &Cx<'_>) -> bool {
        matches!(ty, Ty::Param(_)) && cx.bounds.contains(&(ty, NUMERIC))
    }

    /// The value of a type parameter that stands for a number: its type, noted in `n`.
    pub(super) fn number_param<'a>(&self, n: &'a Node, cx: &mut Cx<'a>) -> Option<Ty> {
        let of_it = |(p, of): &(Ty, Ty)| match p {
            Ty::Param(name) if *name == n.val => number_type(*of),
            _ => None,
        };
        let ty = cx.bounds.iter().find_map(of_it)?;
        cx.note_target(n, CONST, &[Ty::Param(crate::types::intern(&n.val))]);
        Some(ty)
    }

    /// The constant `T::NAME` of a type parameter: its type, noted in `n`. `None` when `name` is
    /// no such name.
    pub(super) fn const_of_param<'a>(
        &self,
        n: &'a Node,
        name: &str,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let (param, name) = self.of_param(name, cx)?;
        let mut all = cx.bounds.iter().filter(|(p, _)| *p == param);
        let (of, ty) = all.find_map(|(_, of)| self.sigs.const_of(*of, name))?;
        let Ty::Dyn(owner, _) = of else {
            return None;
        };
        cx.note_target(n, &format!("{owner}::{name}"), &[param]);
        Some(self.sigs.filled(ty, &[SELF], &[param]))
    }

    /// Notes that the type `ty` has to have the trait `of`, which is looked at when all types
    /// of the function are known. `n` is the node to blame.
    pub(super) fn promise<'a>(&self, ty: Ty, of: Ty, n: &'a Node, cx: &mut Cx<'a>) {
        let is_open = !self.sigs.impls.is_empty() && n.kids.iter().any(|a| is_open_number(a, cx));
        cx.promises.push(Promise {
            ty,
            of,
            by: n,
            is_open,
        });
    }

    /// Reports a whole number whose kind nobody wrote down, where the program has a function
    /// for several kinds. True when it is fine. One that only its use says is of the kind the
    /// function is for, if there is one. If there are several and it is in a variable, the function
    /// around it is looked at again when the end of it is known, and then the variable has the kind
    /// that it got there.
    pub(super) fn is_kind_known(
        &mut self,
        n: &Node,
        got: Ty,
        function: &str,
        cx: &mut Cx<'_>,
    ) -> bool {
        let kinds = match got {
            Ty::I64 if self.sigs.has_both_kinds(function) && is_open_number(n, cx) => {
                vec![super::rust_kinds::I32, Ty::I64]
            }
            Ty::Unkinded(_) => self.sigs.kinds_with(function),
            _ => return true,
        };
        // What no variable holds is met by nothing else, and is an `i32` then.
        let i32 = super::rust_kinds::I32;
        let is_held = |cx: &Cx<'_>| {
            let mut held = cx.vars.iter().filter_map(|v| v.ty);
            held.any(|t| cx.resolve(t).any(&mut |t| t == got))
        };
        let only = match kinds[..] {
            [kind] => Some(kind),
            _ if got != Ty::I64 && kinds.contains(&i32) && !is_held(cx) => Some(i32),
            _ => None,
        };
        let (None, [first, second, ..]) = (only, &kinds[..]) else {
            only.map(|kind| cx.unify(got, kind));
            return true;
        };
        let (first, second) = (first.name(), second.name());
        let msg = format!(
            "this number can be an `{first}` or an `{second}`, and there is a `{function}` for each; say which it is where it gets a name, as in `let n: {first} = 5;`"
        );
        self.error(cx, "E0210", n, msg, None);
        false
    }

    pub(super) fn keep_promises(&mut self, cx: &mut Cx<'_>) {
        for Promise {
            ty,
            of,
            by: n,
            is_open,
        } in std::mem::take(&mut cx.promises)
        {
            let (ty, of) = (cx.resolve(ty), cx.resolve(of));
            if let (Ty::Vec(e @ Ty::Infer(_)), WRITE) = (ty, of) {
                // `let mut out = Vec::new();`
                cx.unify(*e, Ty::Int(crate::types::Whole::U8));
            }
            let found = match self.sigs.dispatched(of).first() {
                Some((_, m)) if is_open && self.sigs.has_both_kinds(&m.name) => {
                    Err(Lack {
                        code: "E0210",
                        msg: format!(
                            "a number here can be an `i32` or an `i64`, and there is a `{}` for each; say which it is where it gets a name, as in `let n: i32 = 5;`",
                            m.name
                        ),
                        fix: None,
                    })
                }
                _ => self.has_trait(ty, of, cx),
            };
            if let Err(lack) = found {
                let path = cx.path_of(n).unwrap_or_default();
                self.emit(lack.code, lack.msg, n.span, path, lack.fix);
            }
        }
    }

    /// The type and the name in `T::new`, for a type parameter `T`.
    pub(super) fn of_param<'n>(&self, name: &'n str, cx: &Cx<'_>) -> Option<(Ty, &'n str)> {
        let (of, function) = name.split_once("::")?;
        let param = cx.generics.iter().find(|g| **g == of && of != SELF)?;
        Some((Ty::Param(param), function))
    }
}
