//! Traits: what a type has to have so that a value of it can go where any type with the
//! trait will do, as in `dyn Shape`, or stand for a type parameter such as `T: Shape`.
//!
//! What is written for a trait belongs to the type, so a type has a trait when it has the
//! functions the trait asks for. A function of a trait is a function with a type parameter
//! more, `Self`, for the type that has it: `Shape::area` for a `Circle` is `Circle::area`,
//! and for a `dyn Shape` it is found in the table that comes with the value.

use crate::defs::{FnSig, Signatures, DEBUG_TEXT, RESERVED_PREFIX};
use crate::types::{intern, Ty, Whole, BUILTIN_TYPES, LEN, PHANTOM, U64};

/// The type parameter of a trait that stands for the type which has it.
pub(crate) const SELF: &str = "Self";

/// The traits of the library that a `dyn` can name: its values can be written with `{}`, or
/// with `{:?}`. Every type has them.
pub(crate) const DISPLAY: Ty = Ty::Dyn("Display", &[]);
pub(crate) const DEBUG: Ty = Ty::Dyn("Debug", &[]);
/// What every value has as well, and by which it can be asked for its type.
pub(crate) const ANY: Ty = Ty::Dyn("Any", &[]);
/// What an `error` keeps of the value it was made of: any value, of which only the type can be
/// asked. No program can name it.
pub(crate) const KEPT: Ty = Ty::Dyn("__Any", &[]);
/// What a type parameter has that stands for one of the types of numbers.
pub(crate) const NUMERIC: Ty = Ty::Dyn("number", &[]);

#[derive(Debug, Default)]
pub struct TraitDef {
    pub generics: Vec<&'static str>,
    /// The traits it builds on. A type with this one has those as well.
    pub above: Vec<Ty>,
    pub methods: Vec<Method>,
    /// The constants it asks for, with their types.
    pub consts: Vec<(String, Ty)>,
}

/// A function that a trait asks for.
#[derive(Debug)]
pub struct Method {
    pub name: String,
    /// Its first type parameters are `Self` and those of the trait.
    pub sig: FnSig,
    /// Which child of the item it is.
    pub at: usize,
}

impl Method {
    fn has_self(ty: Ty) -> bool {
        ty.any(&mut |t| t == Ty::Param(SELF))
    }

    /// Whether it is called on a value.
    pub(crate) fn takes_self(&self) -> bool {
        let first = self.sig.params.first();
        first.is_some_and(|p| p.target() == Ty::Param(SELF))
    }

    /// Why it cannot be found by a value whose type nobody knows. `of_trait` is how many type
    /// parameters the trait has.
    pub(crate) fn needs_type(&self, of_trait: usize) -> Option<&'static str> {
        let rest = self.sig.params.iter().skip(1).chain([&self.sig.ret]);
        if !self.takes_self() {
            Some("takes no `self`")
        } else if self.sig.generics.len() > 1 + of_trait {
            Some("has type parameters of its own")
        } else if rest.copied().any(Self::has_self) {
            Some("takes or gives a `Self`")
        } else {
            None
        }
    }
}

/// What the type parameters `names` stand for where `pattern` is `found`.
fn matched(pattern: Ty, found: Ty, names: &[&'static str], is: &mut [Option<Ty>]) {
    let mut all = |ps: &[Ty], fs: &[Ty]| {
        for (p, f) in ps.iter().zip(fs) {
            matched(*p, *f, names, is);
        }
    };
    match (pattern, found) {
        (Ty::Param(name), found) => {
            if let Some(at) = names.iter().position(|n| *n == name) {
                is[at].get_or_insert(found);
            }
        }
        (Ty::Named(_, ps), Ty::Named(_, fs)) | (Ty::Dyn(_, ps), Ty::Dyn(_, fs)) => all(ps, fs),
        (Ty::Vec(p), Ty::Vec(f)) | (Ty::Ref(p, _), Ty::Ref(f, _)) => all(&[*p], &[*f]),
        (Ty::Fn(ps, p), Ty::Fn(fs, f)) => {
            all(ps, fs);
            all(&[*p], &[*f]);
        }
        _ => {}
    }
}

impl Signatures {
    /// The trait with this full name.
    pub fn trait_def(&self, name: &str) -> Option<&TraitDef> {
        match self.traits.get(name) {
            Some(t) => Some(t),
            None => self.base.and_then(|b| b.trait_def(name)),
        }
    }

    /// The function of a trait by its full name, such as `Shape::area`.
    pub(crate) fn trait_function(&self, full: &str) -> Option<(&TraitDef, &Method)> {
        if self.traits.is_empty() || self.runtime {
            if !crate::streams::is_of_streams(full) {
                return None;
            }
            let (of, name) = full.rsplit_once("::")?;
            let def = self.trait_def(of)?;
            return Some((def, def.methods.iter().find(|m| m.name == name)?));
        }
        let (of, name) = full.rsplit_once("::")?;
        let def = self.trait_def(of)?;
        Some((def, def.methods.iter().find(|m| m.name == name)?))
    }

    /// A trait and all that it builds on, each once.
    pub(crate) fn lineage(&self, of: Ty) -> Vec<Ty> {
        let mut all = vec![of];
        let mut next = 0;
        while let Some(&Ty::Dyn(name, args)) = all.get(next) {
            next += 1;
            let Some(def) = self.trait_def(name) else {
                continue;
            };
            for above in &def.above {
                let above = above.subst(&def.generics, args);
                if !all.contains(&above) {
                    all.push(above);
                }
            }
        }
        all
    }

    /// The traits below a trait whose tables its own table leads to, in order: a `dyn` of it
    /// can become one of these.
    pub(crate) fn widened(&self, of: Ty) -> Vec<Ty> {
        let mut all = self.lineage(of);
        all.retain(|t| *t != of && !matches!(*t, DISPLAY | DEBUG));
        all
    }

    /// The function called `name` that a value with the trait `of` has, and the trait it is
    /// from.
    pub(crate) fn method_of(&self, of: Ty, name: &str) -> Option<(Ty, &Method)> {
        self.lineage(of).into_iter().find_map(|t| {
            let Ty::Dyn(owner, _) = t else {
                return None;
            };
            let methods = &self.trait_def(owner)?.methods;
            Some((t, methods.iter().find(|m| m.name == name)?))
        })
    }

    /// A trait of the program that asks for a function called `name`, the first by its name.
    pub(crate) fn trait_with(&self, name: &str) -> Option<&str> {
        let asks = |t: &TraitDef| t.methods.iter().any(|m| m.name == name);
        let all = self.traits.iter().filter(|(_, t)| asks(t));
        all.map(|(of, _)| of.as_str()).min()
    }

    /// The constant called `name` that a type with the trait `of` has: the trait it is from and
    /// its type.
    pub(crate) fn const_of(&self, of: Ty, name: &str) -> Option<(Ty, Ty)> {
        self.lineage(of).into_iter().find_map(|t| {
            let Ty::Dyn(owner, _) = t else {
                return None;
            };
            let consts = &self.trait_def(owner)?.consts;
            Some((t, consts.iter().find(|(n, _)| n == name)?.1))
        })
    }

    /// The full name of the constant that a constant of a trait is for the type `ty`.
    pub(crate) fn const_for(&self, full: &str, ty: Ty) -> Option<String> {
        let (of, name) = full.rsplit_once("::")?;
        let def = self.traits.get(of)?;
        def.consts.iter().find(|(n, _)| n == name)?;
        self.for_trait(ty, Ty::Dyn(intern(of), &[]), name)
            .or_else(|| self.own_name(ty, name))
    }

    /// The functions a `dyn` value brings along, in the order they have in its table.
    pub(crate) fn dispatched(&self, of: Ty) -> Vec<(Ty, &Method)> {
        let mut all = Vec::new();
        for t in self.lineage(of) {
            let Ty::Dyn(owner, _) = t else {
                continue;
            };
            if let Some(def) = self.trait_def(owner) {
                let count = def.generics.len();
                let own = def.methods.iter();
                all.extend(
                    own.filter(|m| m.needs_type(count).is_none())
                        .map(|m| (t, m)),
                );
            }
        }
        all
    }

    /// The full name of the function that the program has, or would have, for a type.
    pub(crate) fn own_name(&self, ty: Ty, function: &str) -> Option<String> {
        if self.impls.is_empty() {
            return match ty {
                Ty::Named(name, _) | Ty::Dyn(name, _) => Some(format!("{name}::{function}")),
                _ => None,
            };
        }
        if ty == LEN {
            // A program says it for a `usize`, which is a `u64` there, or for any number.
            let said = self.own_name(U64, function);
            return said.or_else(|| self.own_name(Ty::I64, function));
        }
        if let Some(of) = library_name(ty) {
            let known = |of: String| {
                let all = self.impls.get(&format!("{of}::{function}"))?;
                all.first().cloned()
            };
            let others = || {
                // A number whose kind nobody wrote down is an `i64`.
                let kinds = [Whole::I32, Whole::U32, Whole::U64, Whole::U8, Whole::I16];
                let kinds = kinds.into_iter().chain([Whole::U16, Whole::I8]);
                let kinds = kinds.filter(|_| matches!(ty, Ty::I64 | Ty::Unkinded(_)));
                kinds.map(|k| format!("<{}>", k.name())).find_map(known)
            };
            return known(of).or_else(others);
        }
        let (Ty::Named(name, _) | Ty::Dyn(name, _)) = ty else {
            return None;
        };
        let elsewhere = self.impls.get(&format!("<{name}>::{function}"));
        let elsewhere = elsewhere.and_then(|all| all.first().cloned());
        Some(elsewhere.unwrap_or_else(|| format!("{name}::{function}")))
    }

    /// The function of this name that a type has for a trait: one of its own, or one that the
    /// program has for every type.
    pub(crate) fn function_of(&self, ty: Ty, function: &str) -> Option<(String, &FnSig)> {
        if function.starts_with(RESERVED_PREFIX) {
            return self.stream_function(ty, function);
        }
        if let Some(full) = self.own_name(ty, function) {
            if let Some(sig) = self.function(&full) {
                return Some((full, sig));
            }
        }
        let full = self.every.get(function)?;
        Some((full.clone(), self.function(full)?))
    }

    /// The full name of what a type has for the trait `of` under a name that it has more than
    /// once: `<Dog as Pet>::name`.
    pub(crate) fn for_trait(&self, ty: Ty, of: Ty, function: &str) -> Option<String> {
        if self.impls.is_empty() {
            return None;
        }
        let Ty::Dyn(by, _) = of else {
            return None;
        };
        let owner = match (library_name(ty), ty) {
            (Some(name), _) => name,
            (None, Ty::Named(name, _) | Ty::Dyn(name, _)) => name.to_string(),
            _ => return None,
        };
        let owner = owner.trim_matches(['<', '>']);
        let known = format!("<{owner} as {}>::{function}", crate::defs::last_part(by));
        self.impls.get(&known)?.first().cloned()
    }

    /// The traits for which a type has a function of its own of this name, see `for_trait`.
    pub(crate) fn traits_with(&self, ty: Ty, function: &str) -> Vec<&str> {
        let traits = self.traits.keys();
        let mut all: Vec<&str> = traits
            .filter(|of| {
                self.for_trait(ty, Ty::Dyn(intern(of), &[]), function)
                    .is_some()
            })
            .map(String::as_str)
            .collect();
        all.sort_unstable();
        all
    }

    /// The function that a type has for the function `function` of the trait `of`.
    pub(crate) fn function_by(&self, ty: Ty, of: Ty, function: &str) -> Option<(String, &FnSig)> {
        match self.for_trait(ty, of, function) {
            Some(full) => {
                let sig = self.function(&full)?;
                Some((full, sig))
            }
            None => self.function_of(ty, function),
        }
    }

    /// The kinds of whole numbers for which the program has a function of this name.
    pub(crate) fn kinds_with(&self, function: &str) -> Vec<Ty> {
        let kinds = [Whole::I32, Whole::I16, Whole::I8, Whole::U8, Whole::U16];
        let kinds = kinds
            .into_iter()
            .chain([Whole::U32, Whole::U64])
            .map(Ty::Int);
        let has = |t: &Ty| {
            let of = format!("<{}>::{function}", t.name());
            self.impls.contains_key(&of)
        };
        kinds.chain([Ty::I64]).filter(has).collect()
    }

    /// Whether the program has a function of this name for an `i32` and another for an `i64`.
    pub(crate) fn has_both_kinds(&self, function: &str) -> bool {
        let has = |kind: &str| self.impls.contains_key(&format!("<{kind}>::{function}"));
        !self.impls.is_empty() && has("i32") && has("i64")
    }

    /// Whether the program has the functions of the trait `of` for functions.
    pub(crate) fn has_functions_for(&self, of: Ty) -> bool {
        let of = self.dispatched(of);
        let has = |name: &str| self.impls.contains_key(&format!("{FUNCTION}::{name}"));
        !of.is_empty() && of.iter().all(|(_, m)| has(&m.name))
    }

    /// Whether the program has a function of this name for a type.
    pub(crate) fn has_own(&self, ty: Ty, function: &str) -> bool {
        let own = self.own_name(ty, function);
        own.is_some_and(|full| self.function(&full).is_some())
    }

    /// The function `name` that belongs to a type, with its type arguments there. `rest` are
    /// those of the function itself, after the ones of the type.
    pub(crate) fn function_for(
        &self,
        ty: Ty,
        name: &str,
        rest: &[Ty],
    ) -> Option<(&'static str, &'static [Ty])> {
        let (full, sig) = self.function_of(ty, name)?;
        self.with_types(ty, (full, sig), rest)
    }

    /// The same for a function of the trait `of`, or for one by its full name.
    pub(crate) fn function_for_trait(
        &self,
        ty: Ty,
        of: Ty,
        name: &str,
        rest: &[Ty],
    ) -> Option<(&'static str, &'static [Ty])> {
        self.with_types(ty, self.function_by(ty, of, name)?, rest)
    }

    /// The type arguments that a function of the type `ty` has for a value of it.
    fn with_types(
        &self,
        ty: Ty,
        (full, sig): (String, &FnSig),
        rest: &[Ty],
    ) -> Option<(&'static str, &'static [Ty])> {
        let name = crate::defs::last_part(&full);
        let mut is = vec![None; sig.generics.len()];
        let is_same = |of: Ty| {
            let is_kind = match (of, ty) {
                (Ty::Vec(_), Ty::Vec(_)) => true,
                (Ty::Named(a, _), Ty::Named(b, _)) => a == b,
                _ => false,
            };
            of == ty || is_kind || self.own_name(of, name).as_ref() == Some(&full)
        };
        match sig.params.first().map(|p| p.target()) {
            Some(of) if matches!(of, Ty::Param(_)) || is_same(of) => {
                matched(of, ty, &sig.generics, &mut is);
            }
            // One that makes a value takes the type parameters as they stand.
            _ => {
                if let Ty::Named(_, args) = ty {
                    is.iter_mut().zip(args).for_each(|(i, a)| *i = Some(*a));
                }
            }
        }
        let mut rest = rest.iter().copied();
        let args: Option<Vec<Ty>> = is.into_iter().map(|t| t.or_else(|| rest.next())).collect();
        Some((intern(&full), Ty::leak_all(&args?)))
    }

    /// The `dyn` among the parts of a value of this type, if there is one.
    pub(crate) fn has_object(&self, ty: Ty) -> Option<Ty> {
        self.object_in(ty, &|of| matches!(of, Ty::Dyn(..)), false)
    }

    /// The same for one that cannot be written out: neither its trait nor one that is written
    /// for the `dyn` itself says how. So it is with a `PhantomData`, which names its type.
    pub(crate) fn unwritten(&self, ty: Ty) -> Option<Ty> {
        let is_one = |of: Ty| {
            if !matches!(of, Ty::Dyn(..)) {
                return matches!(of, Ty::Named(PHANTOM, _));
            }
            let has_own = self.has_own(of, "to_string") || self.has_own(of, DEBUG_TEXT);
            let all = self.lineage(of);
            // One that can only be asked for its type says so.
            !has_own && of != ANY && !all.contains(&DISPLAY) && !all.contains(&DEBUG)
        };
        self.object_in(ty, &is_one, true)
    }

    /// `is_one` says which ones count. What a type of the program has a text of its own for is
    /// not looked into then.
    fn object_in(&self, ty: Ty, is_one: &dyn Fn(Ty) -> bool, by_text: bool) -> Option<Ty> {
        let mut seen: Vec<&'static str> = Vec::new();
        let mut pending = vec![ty];
        let mut found = None;
        while let Some(t) = pending.pop() {
            t.any(&mut |part| {
                match part {
                    KEPT => {}
                    Ty::Dyn(..) | Ty::Named(PHANTOM, _) if is_one(part) => found = Some(part),
                    Ty::Named(name, _) if !seen.contains(&name) => {
                        seen.push(name);
                        let has_text = by_text
                            && (self.has_own(part, "to_string") || self.has_own(part, DEBUG_TEXT));
                        if let Some(def) = self.type_def(name).filter(|_| !has_text) {
                            pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                        }
                    }
                    _ => {}
                }
                found.is_some()
            });
            if found.is_some() {
                break;
            }
        }
        found
    }
}

/// What stands for every type of functions there. A program has such a trait for one kind of them.
pub(crate) const FUNCTION: &str = "<fn>";

/// What stands for a type of the library in the names of the functions that a program has for
/// it, as in `<vec>::total`. No module can have this name. What belongs to a type of another
/// module is named in the same way: `<shapes::Square>::total`.
pub(crate) fn library_name(ty: Ty) -> Option<String> {
    Some(match ty {
        Ty::Vec(_) | Ty::Arr(..) | Ty::Slice(..) => "<vec>".to_string(),
        Ty::Named(name, _) if BUILTIN_TYPES.contains(&name) => format!("<{name}>"),
        Ty::String => "<string>".to_string(),
        // `impl<F: Fn(i64) -> i64> Shape for F`
        Ty::Fn(..) => FUNCTION.to_string(),
        ty if ty.is_scalar() => format!("<{}>", ty.name()),
        _ => return None,
    })
}
