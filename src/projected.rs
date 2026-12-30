//! Types that follow from another one: `V::Out` for what `V` says about a trait with `type Out;`,
//! and `T::Err` for what goes wrong when a `T` is read from a text.
//!
//! Such a type is written `Named("::Out", [V])`. As long as `V` is a type parameter it is a type
//! of its own; once `V` is known, the functions `V` has for the trait say what it is: where the
//! trait has `Self::Out`, they have the type itself.

use crate::defs::Signatures;
use crate::traits::SELF;
use crate::types::{intern, Ty, I128, U128};

/// Whether it is the name of a type that follows from another one.
pub(crate) fn follows(name: &str) -> bool {
    name.starts_with("::")
}

/// Whether part of a type follows from another one.
pub(crate) fn has_following(ty: Ty) -> bool {
    ty.any(&mut |t| matches!(t, Ty::Named(name, _) if follows(name)))
}

/// The type `name` of `of`, as in `V::Out`.
pub(crate) fn following(of: Ty, name: &str) -> Ty {
    Ty::Named(intern(&format!("::{name}")), Ty::leak_all(&[of]))
}

/// `Unit = Meters` among the type arguments of a trait, behind all others.
pub(crate) fn said(name: &str, is: Ty) -> Ty {
    Ty::Named(intern(&format!("{name} =")), Ty::leak_all(&[is]))
}

/// The name and the type of such an argument.
pub(crate) fn what_is_said(arg: Ty) -> Option<(&'static str, Ty)> {
    match arg {
        Ty::Named(name, [is]) => Some((name.strip_suffix(" =")?, *is)),
        _ => None,
    }
}

/// The type arguments of a trait without these.
pub(crate) fn plain(args: &'static [Ty]) -> &'static [Ty] {
    let count = args.iter().take_while(|a| what_is_said(**a).is_none());
    &args[..count.count()]
}

/// The trait without what is said about its types.
pub(crate) fn plain_trait(of: Ty) -> Ty {
    match of {
        Ty::Dyn(name, args) => Ty::Dyn(name, plain(args)),
        of => of,
    }
}

/// What stands in `found` where `asked` has the type that is looked for.
fn part_at(asked: Ty, found: Ty, wanted: Ty) -> Option<Ty> {
    let all = |xs: &[Ty], ys: &[Ty]| {
        let mut both = xs.iter().zip(ys);
        both.find_map(|(x, y)| part_at(*x, *y, wanted))
    };
    if asked == wanted {
        return Some(found);
    }
    match (asked, found) {
        (Ty::Named(_, xs), Ty::Named(_, ys)) | (Ty::Dyn(_, xs), Ty::Dyn(_, ys)) => all(xs, ys),
        (Ty::Vec(x), Ty::Vec(y))
        | (Ty::Slice(x, _), Ty::Slice(y, _))
        | (Ty::Ref(x, _), Ty::Ref(y, _)) => part_at(*x, *y, wanted),
        (Ty::Fn(xs, x), Ty::Fn(ys, y)) => all(xs, ys).or_else(|| part_at(*x, *y, wanted)),
        _ => None,
    }
}

/// By which function another type is made of a value of type `from`, for [`Signatures::error_of_reading`].
pub(crate) fn tried_from(from: Ty) -> &'static str {
    match from {
        Ty::Char => "try_from a character",
        _ => "try_from",
    }
}

impl Signatures {
    /// What can go wrong when a value of this type is made by the function `by`.
    pub(crate) fn error_of_reading(&self, ty: Ty, by: &str) -> Option<Ty> {
        let is_character = by == tried_from(Ty::Char);
        let by = if is_character { "try_from" } else { by };
        Some(match ty {
            _ if is_character && ty.is_whole() => Ty::named("TryFromCharError"),
            Ty::Char if by == "try_from" => Ty::named("CharTryFromError"),
            _ if by == "try_from" && (ty.is_whole() || ty.is_wide()) => {
                Ty::named("TryFromIntError")
            }
            Ty::I64 | Ty::Int(_) | Ty::Unkinded(_) | U128 | I128 => Ty::named("ParseIntError"),
            Ty::F64 | Ty::F32 => Ty::named("ParseFloatError"),
            Ty::Bool => Ty::named("ParseBoolError"),
            Ty::Char => Ty::named("ParseCharError"),
            Ty::String => Ty::String,
            Ty::Param(_) => following(ty, if by == "from_str" { "Err" } else { "Error" }),
            Ty::Named(name, _) => {
                let sig = self.function(&format!("{name}::{by}"))?;
                match sig.ret {
                    Ty::Named("result", [_, e]) => *e,
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// What `V::Out` is for the type `of`, or `None` when nothing says so.
    fn what_follows(&self, name: &str, of: Ty) -> Option<Ty> {
        match name {
            "::Err" => return self.error_of_reading(of, "from_str"),
            "::Error" if of.is_whole() || of.is_wide() => {
                return self.error_of_reading(of, "try_from")
            }
            _ if matches!(of, Ty::Dyn(..)) => {
                // `dyn Source<Item = i64>`
                let Ty::Dyn(_, args) = of else {
                    return None;
                };
                let known = args.iter().filter_map(|a| what_is_said(*a));
                let mut known = known.filter(|(own, _)| *own == &name[2..]);
                return known.next().map(|(_, is)| is);
            }
            "::Item" => {
                if let Some(elem) = of.element().or(of.items()) {
                    return Some(elem);
                }
            }
            _ => {}
        }
        let wanted = following(Ty::Param(SELF), name.trim_start_matches(':'));
        for (trait_name, def) in &self.traits {
            for m in &def.methods {
                let mut asked = m.sig.params.iter().chain([&m.sig.ret]);
                if !asked.any(|t| t.any(&mut |t| t == wanted)) {
                    continue;
                }
                let by = Ty::Dyn(crate::types::intern(trait_name), &[]);
                let Some((full, args)) = self.function_for_trait(of, by, &m.name, &[]) else {
                    continue;
                };
                let has = self.function(full)?;
                let types = m.sig.params.iter().chain([&m.sig.ret]);
                let given = has.params.iter().chain([&has.ret]);
                let mut both = types.zip(given);
                let found = both.find_map(|(t, g)| part_at(*t, *g, wanted));
                if let Some(found) = found {
                    return Some(self.filled(found, &has.generics, args));
                }
            }
        }
        None
    }

    /// The type with `args` for the type parameters `names`, and with every type that follows
    /// from one of these if that is known then.
    pub(crate) fn filled(&self, ty: Ty, names: &[&'static str], args: &[Ty]) -> Ty {
        if !has_following(ty) {
            return ty.subst(names, args);
        }
        ty.map(&mut |t| match t {
            Ty::Param(_) => Some(t.subst(names, args)),
            Ty::Named(name, [of]) if follows(name) => {
                let of = self.filled(*of, names, args);
                let is_open = matches!(of, Ty::Param(_) | Ty::Infer(_));
                let known = (!is_open).then(|| self.what_follows(name, of)).flatten();
                Some(known.unwrap_or(Ty::Named(name, Ty::leak_all(&[of]))))
            }
            _ => None,
        })
    }
}
