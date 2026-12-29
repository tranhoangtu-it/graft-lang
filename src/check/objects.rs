//! Traits: what they ask for, whether a type has it, and values that become a `dyn Shape`
//! where one is called for.

use crate::ast::{type_params, Kind, Node};
use crate::defs::{last_part, written_bound};
use crate::diag::Fix;
use crate::patch::PatchOp;
use crate::suggest::closest;
use crate::traits::SELF;
use crate::types::{Ty, BUILTIN_TYPES};

use super::context::Cx;
use super::types::Position;
use super::Checker;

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
        if let Some(def) = self.sigs.trait_def(name) {
            let takes = def.generics.len();
            if takes != args.len() {
                let given = args.len();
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
            _ if name == "Any" => {
                "; what a value is cannot be asked later, so an `enum` holds one of several types and `match` tells which".to_string()
            }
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
        if cx.takes(n, want, got) {
            return true;
        }
        let (want, got) = (cx.resolve(want), cx.resolve(got));
        let is_value = !matches!(
            got,
            Ty::Unit | Ty::Fn(..) | Ty::Arr(..) | Ty::Slice(..) | Ty::Ref(..)
        );
        if !matches!(want, Ty::Dyn(..)) || !is_value {
            return false;
        }
        if let (Ty::Dyn(from, _), Ty::Dyn(to, _)) = (got, want) {
            let builds_on = self.sigs.lineage(got).contains(&want);
            if builds_on {
                let msg = format!(
                    "a `dyn {from}` does not become a `dyn {to}`, although it has the functions of `{to}`; take a `dyn {from}` here, or a value whose type is known"
                );
                self.error(cx, "E0514", n, msg, None);
            }
            return builds_on;
        }
        if let Err(lack) = self.has_trait(got, want, cx) {
            self.error(cx, lack.code, n, lack.msg, lack.fix);
        }
        true
    }

    /// Whether a type has the trait `of`, or what it lacks.
    fn has_trait(&mut self, ty: Ty, of: Ty, cx: &mut Cx<'_>) -> Result<(), Lack> {
        let ty = cx.resolve(ty);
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
        if known.any(|t| cx.unify(t, of)) || matches!(of, Ty::Dyn("Display" | "Debug", _)) {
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
            let Ty::Dyn(owner, args) = part else {
                continue;
            };
            let Some(def) = sigs.trait_def(owner) else {
                continue;
            };
            let name = last_part(owner);
            // What depends on them has to be looked at again when one of them changes.
            self.implied
                .extend(def.methods.iter().map(|m| m.name.clone()));
            let own = |m: &str| sigs.function_of(ty, m);
            let missing = def.methods.iter().filter(|m| own(&m.name).is_none());
            let missing: Vec<&str> = missing.map(|m| m.name.as_str()).collect();
            if !missing.is_empty() {
                return Err(Lack::new(format!(
                    "`{0}` does not have the trait `{name}`: it has no {1}; write it in `impl {name} for {0} {{ .. }}`",
                    ty.name(),
                    listed(&missing)
                )));
            }
            for m in &def.methods {
                let Some((full, has)) = own(&m.name) else {
                    continue;
                };
                let of_type: Vec<Ty> = has.generics.iter().map(|_| cx.fresh()).collect();
                let mut asked = vec![ty];
                asked.extend(args);
                asked.extend(m.sig.generics.iter().skip(asked.len()).map(|_| cx.fresh()));
                let fill = |t: &Ty| t.subst(&has.generics, &of_type);
                let want = |t: &Ty| t.subst(&m.sig.generics, &asked);
                let mut types = m.sig.params.iter().chain([&m.sig.ret]);
                let mut given = has.params.iter().chain([&has.ret]);
                let fits = has.params.len() == m.sig.params.len()
                    && types.all(|t| given.next().is_some_and(|g| cx.unify(want(t), fill(g))));
                if !fits {
                    let written = |params: &[Ty], ret: Ty| Ty::Fn(Ty::leak_all(params), ret.leak());
                    let asked: Vec<Ty> = m.sig.params.iter().map(want).collect();
                    return Err(Lack::new(format!(
                        "`{full}` is a `{}`, and the trait `{name}` asks for a `{}`",
                        written(&has.params, has.ret).name(),
                        written(&asked, want(&m.sig.ret)).name()
                    )));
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
        let Some(Ty::Dyn(name, _)) = self.sigs.unwritten(ty) else {
            return true;
        };
        let name = last_part(name);
        let msg = format!(
            "a `dyn {name}` cannot be printed, since its trait does not say so; declare `trait {name}: Display` or `trait {name}: Debug`"
        );
        self.error(cx, "E0207", n, msg, None);
        false
    }

    /// Reports that something else would come to lie where a value of a known type is.
    pub(super) fn no_other_object(&mut self, n: &Node, cx: &Cx<'_>) {
        let msg = "a `&mut dyn` can stand for a value of a type that whoever lent it knows, so none of another type can take its place; give the new one back, or keep it in a struct or an `option` and change that";
        self.error(cx, "E0406", n, msg.to_string(), None);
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

    /// Notes that the type `ty` has to have the trait `of`, which is looked at when all types
    /// of the function are known. `n` is the node to blame.
    pub(super) fn promise<'a>(&self, ty: Ty, of: Ty, n: &'a Node, cx: &mut Cx<'a>) {
        cx.promises.push((ty, of, n));
    }

    pub(super) fn keep_promises(&mut self, cx: &mut Cx<'_>) {
        for (ty, of, n) in std::mem::take(&mut cx.promises) {
            let (ty, of) = (cx.resolve(ty), cx.resolve(of));
            if let Err(lack) = self.has_trait(ty, of, cx) {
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
