//! What a placeholder such as `{:.2?}` asks of the value it is for.

use crate::types::{Ty, BUILTIN_TYPES, ERROR, JSON_VALUE};

use super::Checker;

/// Whether it is a list of numbers that are never negative.
pub(super) fn has_no_signs(ty: Ty) -> bool {
    let is_whole = |t: Ty| matches!(t, Ty::Int(kind) if !kind.is_signed());
    ty.target()
        .element()
        .is_some_and(|t| is_whole(t) || has_no_signs(t))
}

impl Checker<'_> {
    /// Whether every number in the text that `{:?}` makes of a value can be written anew with
    /// other digits or a width: they have to be of one size, and there has to be nothing else
    /// that looks like a number.
    pub(super) fn numbers_inside(&self, ty: Ty) -> bool {
        let mut parts = Vec::new();
        self.types_inside(ty, &mut parts);
        let has = |t: Ty| parts.contains(&t);
        let is_text = |t: &Ty| {
            matches!(
                t,
                Ty::Named("SocketAddr" | "IpAddr" | "std::Ipv4Addr" | JSON_VALUE, _)
            )
        };
        !(has(Ty::F64) && has(Ty::F32) || has(ERROR) || parts.iter().any(is_text))
    }

    /// Adds the types of everything inside of a value.
    fn types_inside(&self, ty: Ty, parts: &mut Vec<Ty>) {
        if parts.contains(&ty) {
            return;
        }
        parts.push(ty);
        match ty {
            Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => {
                self.types_inside(*t, parts)
            }
            Ty::Named(name, args) => {
                args.iter().for_each(|t| self.types_inside(*t, parts));
                let is_own = !BUILTIN_TYPES.contains(&name);
                let def = self.sigs.type_def(name).filter(|_| is_own);
                for slot in def.iter().flat_map(|d| &d.members).flat_map(|m| &m.slots) {
                    let generics = def.map_or(&[][..], |d| &d.generics);
                    self.types_inside(self.sigs.filled(slot.ty, generics, args), parts);
                }
            }
            _ => {}
        }
    }
}
