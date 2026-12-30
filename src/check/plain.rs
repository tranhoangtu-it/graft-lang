//! What a function does besides giving a value, as far as somebody could tell when it is called,
//! how often, and in which order with others. Rust calls the functions of a chain for one value
//! after the other. Making a list with all values of one function before the next one is called
//! is as good only if nobody can tell, and that takes a proof: what is not known here to be
//! harmless counts as something that shows.

use crate::ast::{Kind, Node};
use crate::defs::{last_part, Signatures};
use crate::types::{is_tuple, Ty, Whole, BIG, BUILTIN_TYPES};

use super::special::number_type;

/// How much of a function can be seen from outside of it, besides what it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Shows {
    Nothing,
    /// It may not come back: it ends the program, or runs for ever. Nothing else shows.
    End,
    /// It prints or changes something, or reads what others may change.
    More,
}

/// The same with the expression that is to blame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen<'n> {
    pub(crate) shows: Shows,
    pub(crate) by: &'n Node,
}

/// The modules of the library whose functions do nothing but give a value or change what they
/// are given.
const OF_VALUES: [&str; 20] = [
    "vec",
    "string",
    "option",
    "result",
    "map",
    "set",
    "BTreeMap",
    "BTreeSet",
    "deque",
    "heap",
    "BinaryHeap",
    "range",
    "char",
    "bool",
    "i64",
    "f64",
    "f32",
    "big",
    "u128",
    "i128",
];

/// The same among those that belong to no kind of value.
const OF_ANY_VALUE: [&str; 21] = [
    "min",
    "max",
    "clamp",
    "cmp",
    "partial_cmp",
    "hash",
    "clone_from",
    "exchange",
    "drop",
    "empty",
    "take",
    "replace",
    "try_into",
    "new_map",
    "new_set",
    "new_heap",
    "new_binary_heap",
    "new_btree_map",
    "new_btree_set",
    "new_deque",
    "any_error",
];

/// Functions of these modules that can end the program although they do not ask for the place
/// that is to blame, and the one that starts threads.
const CAN_END: [&str; 7] = [
    "option::insert",
    "option::get_or_insert",
    "option::get_or_insert_with",
    "vec::swap_with_slice",
    "i64::wrapping_pow",
    "i64::overflowing_pow",
    "vec::par_map",
];

/// What a type of the program can have a function for that nobody has to call by its name.
const IMPLIED: [&str; 12] = [
    "eq",
    "cmp",
    "partial_cmp",
    "hash",
    "clone",
    "drop",
    "to_string",
    "from_str",
    "try_from",
    "default",
    "next",
    "into_iter",
];

/// What shows of a function of the library that is given nothing of the program to call.
/// Everything that is not in one of the lists does more than give a value.
pub(crate) fn of_library(full: &str, sigs: &Signatures) -> Shows {
    let Some(name) = full.strip_prefix("std::") else {
        return Shows::More;
    };
    let is_known = match name.rsplit_once("::") {
        Some((module, _)) => OF_VALUES.contains(&module) || Whole::of_name(module).is_some(),
        None => OF_ANY_VALUE.contains(&name),
    };
    match sigs.function(full).filter(|_| is_known) {
        Some(sig) if sig.effects.is_empty() && !sig.is_static => {
            match sig.wants_place || sig.never || CAN_END.contains(&name) {
                true => Shows::End,
                false => Shows::Nothing,
            }
        }
        _ => Shows::More,
    }
}

/// Whether comparing, copying, writing out and freeing values of a type calls no function of
/// the program, and none of what they lead to can be changed by others.
pub(super) fn is_plain(ty: Ty, sigs: &Signatures) -> bool {
    fn look(ty: Ty, sigs: &Signatures, seen: &mut Vec<Ty>) -> bool {
        match ty {
            Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => look(*t, sigs, seen),
            Ty::Fn(..) | Ty::Dyn(..) | Ty::Param(_) | Ty::Infer(_) => false,
            Ty::Named(name, args) => {
                if seen.contains(&ty) {
                    return true;
                }
                seen.push(ty);
                let is_handle = ty.handle().is_some() && name != "arc";
                if is_handle || !args.iter().all(|a| look(*a, sigs, seen)) {
                    return false;
                }
                if BUILTIN_TYPES.contains(&name) || is_tuple(name) {
                    let is_value = OF_VALUES.contains(&name) || crate::types::is_error(name);
                    return is_value
                        || is_tuple(name)
                        || matches!(name, "arc" | "Ordering" | "Reverse")
                        || Whole::of_name(name).is_some();
                }
                let is_own = IMPLIED.iter().any(|f| sigs.function_of(ty, f).is_some());
                let Some(def) = sigs.type_def(name).filter(|_| !is_own) else {
                    return false;
                };
                let slots = def.members.iter().flat_map(|m| &m.slots);
                let mut parts = slots.map(|s| s.ty.subst(&def.generics, args));
                parts.all(|t| look(t, sigs, seen))
            }
            _ => true,
        }
    }
    look(ty, sigs, &mut Vec::new())
}

/// Whether something is done when a value of this type goes away.
pub(super) fn has_end(ty: Ty, sigs: &Signatures) -> bool {
    fn look(ty: Ty, sigs: &Signatures, seen: &mut Vec<&'static str>) -> bool {
        match ty {
            Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => look(*t, sigs, seen),
            Ty::Dyn(..) | Ty::Param(_) => true,
            Ty::Named(name, args) => {
                if sigs.destructor(ty).is_some() || args.iter().any(|a| look(*a, sigs, seen)) {
                    return true;
                }
                if seen.contains(&name) {
                    return false;
                }
                seen.push(name);
                let slots = sigs.type_def(name).map(|def| &def.members);
                let mut slots = slots.into_iter().flatten().flat_map(|m| &m.slots);
                slots.any(|s| !matches!(s.ty, Ty::Param(_)) && look(s.ty, sigs, seen))
            }
            _ => false,
        }
    }
    look(ty, sigs, &mut Vec::new())
}

/// What shows when an expression is evaluated, or a function called that is written there or
/// named, and the first expression that shows the most.
pub(crate) fn seen<'n>(n: &'n Node, sigs: &Signatures) -> Seen<'n> {
    let mut look = Look {
        sigs,
        most: Seen {
            shows: Shows::Nothing,
            by: n,
        },
    };
    look.at(n);
    look.most
}

/// The same for an argument that is a function which will be called.
pub(crate) fn seen_when_called<'n>(f: &'n Node, sigs: &Signatures) -> Seen<'n> {
    let more = |by: &'n Node| Seen {
        shows: Shows::More,
        by,
    };
    let is_acting = super::acts(f);
    let own = match f.ty.get() {
        // The end of what it is given or gives, which comes when it has run.
        Some(Ty::Fn(params, ret)) => params.iter().chain([ret]).any(|t| has_end(*t, sigs)),
        _ => true,
    };
    if f.kind != Kind::Lambda {
        // One of the library by its name.
        return match f.target.get() {
            Some(Ty::Named(full, types)) if !own && types.iter().all(|t| is_plain(*t, sigs)) => {
                Seen {
                    shows: of_library(full, sigs),
                    by: f,
                }
            }
            _ => more(f),
        };
    }
    let found = seen(f, sigs);
    if found.shows == Shows::More || !(is_acting || own) {
        return found;
    }
    more(f)
}

struct Look<'n, 's> {
    sigs: &'s Signatures,
    most: Seen<'n>,
}

impl<'n> Look<'n, '_> {
    fn note(&mut self, shows: Shows, by: &'n Node) {
        if shows > self.most.shows {
            self.most = Seen { shows, by };
        }
    }

    fn all(&mut self, nodes: &'n [Node]) {
        for k in nodes {
            if self.most.shows == Shows::More {
                return;
            }
            self.at(k);
        }
    }

    fn is_plain(&self, n: &Node) -> bool {
        n.ty.get().is_some_and(|ty| is_plain(ty, self.sigs))
    }

    fn at(&mut self, n: &'n Node) {
        match n.kind {
            Kind::Int
            | Kind::Float
            | Kind::Char
            | Kind::Bool
            | Kind::Str
            | Kind::Break
            | Kind::Continue
            | Kind::Type
            | Kind::Bind
            | Kind::Pattern
            | Kind::RangePattern
            | Kind::OneOf => {}
            Kind::Var => match n.target.get() {
                Some(Ty::Named(full, _)) if self.sigs.function(full).is_some() => {
                    // A `static`, whose value is worked out by whoever asks first.
                    self.note(Shows::More, n);
                }
                _ => {}
            },
            Kind::Field
            | Kind::Ref
            | Kind::As
            | Kind::FieldInit
            | Kind::ArrayLit
            | Kind::Block
            | Kind::ExprStmt
            | Kind::Return
            | Kind::If
            | Kind::Match
            | Kind::Arm
            | Kind::Guard
            | Kind::Lambda
            | Kind::Range => self.all(&n.kids),
            Kind::StructLit => {
                self.all(&n.kids);
                self.ends(n);
            }
            Kind::Let | Kind::LetMut | Kind::LetTuple | Kind::Assign | Kind::AssignTuple => {
                self.all(&n.kids);
                self.called(n);
                n.kids.last().into_iter().for_each(|value| self.ends(value));
            }
            Kind::Try => {
                self.all(&n.kids);
                self.called(n);
            }
            Kind::Unary => {
                self.all(&n.kids);
                self.called(n);
            }
            Kind::Binary => {
                self.all(&n.kids);
                self.operator(n);
            }
            Kind::Index | Kind::AssignIndex => {
                self.all(&n.kids);
                match n.target.get() {
                    Some(_) => self.note(Shows::More, n),
                    None => self.note(Shows::End, n),
                }
            }
            Kind::ArrayRepeat => {
                self.all(&n.kids);
                if n.kids.last().is_none_or(|count| count.kind != Kind::Int) {
                    self.note(Shows::End, n);
                }
            }
            Kind::While | Kind::Loop | Kind::Labeled => {
                self.all(&n.kids);
                self.note(Shows::End, n);
            }
            Kind::ForRange | Kind::ForThrough => {
                self.all(&n.kids);
                if n.kids[..2].iter().any(|end| end.kind != Kind::Int) {
                    self.note(Shows::End, n);
                }
            }
            Kind::ForEach => {
                self.all(&n.kids);
                let has_end = match n.kids[0].ty.get().map(Ty::target) {
                    Some(Ty::Named(name, _)) => {
                        matches!(
                            name,
                            "map" | "set" | "deque" | "heap" | "BTreeMap" | "BTreeSet"
                        )
                    }
                    Some(ty) => ty.element().is_some() || ty == Ty::String,
                    None => false,
                };
                if !has_end {
                    self.note(Shows::End, n);
                }
                if !matches!(n.target.get(), None | Some(Ty::Named("" | super::TAKEN, _))) {
                    self.note(Shows::More, n);
                }
            }
            Kind::Call => {
                self.all(&n.kids);
                self.call(n);
            }
            _ => self.note(Shows::More, n),
        }
    }

    /// Something that is done when a value goes away.
    fn ends(&mut self, n: &'n Node) {
        if n.ty.get().is_none_or(|ty| has_end(ty, self.sigs)) {
            self.note(Shows::More, n);
        }
    }

    /// The function that stands for an operator or a conversion, if there is one.
    fn called(&mut self, n: &'n Node) {
        if let Some(Ty::Named(full, types)) = n.target.get() {
            if self.sigs.function(full).is_some() {
                self.function(n, full, types);
            }
        }
    }

    fn operator(&mut self, n: &'n Node) {
        if n.target.get().is_some() {
            return self.called(n);
        }
        match n.val.as_str() {
            "/" | "%" => {
                let is_float = matches!(n.ty.get(), Some(Ty::F64 | Ty::F32));
                if !is_float && !self.is_number_to_divide_by(&n.kids[1]) {
                    self.note(Shows::End, n);
                }
            }
            "==" | "!=" | "<" | "<=" | ">" | ">=" if !n.kids.iter().all(|k| self.is_plain(k)) => {
                self.note(Shows::More, n);
            }
            _ => {}
        }
    }

    /// Whether it is a number that is written there and neither 0 nor -1, which the least
    /// number cannot be divided by.
    fn is_number_to_divide_by(&self, n: &Node) -> bool {
        match (n.kind, n.target.get()) {
            (Kind::Int, _) => crate::ast::int_value(&n.val) != Some(0),
            (Kind::Var, Some(Ty::Named(full, _))) => self.sigs.constant(full).is_some_and(|c| {
                c.value.kind == Kind::Int && self.is_number_to_divide_by(&c.value)
            }),
            _ => false,
        }
    }

    fn call(&mut self, n: &'n Node) {
        let Some(Ty::Named(full, types)) = n.target.get() else {
            // A function that a variable holds.
            return self.note(Shows::More, n);
        };
        if full == super::SAME || self.sigs.variant(full).is_some() {
            return;
        }
        if self.sigs.function(full).is_none() {
            return self.builtin(n, last_part(full));
        }
        self.function(n, full, types);
    }

    fn function(&mut self, n: &'n Node, full: &str, types: &[Ty]) {
        if full.starts_with("std::iter::") {
            // There may be no end to the values.
            return self.note(Shows::End, n);
        }
        let shows = match types.iter().all(|t| is_plain(*t, self.sigs)) {
            true => of_library(full, self.sigs),
            false => Shows::More,
        };
        self.note(shows, n);
        // A function it is given may be called there; one that is written there was looked at.
        for k in &n.kids {
            let f = if k.kind == Kind::Ref { &k.kids[0] } else { k };
            let is_function = matches!(k.ty.get().map(Ty::target), Some(Ty::Fn(..)));
            if is_function && f.kind != Kind::Lambda {
                let found = seen_when_called(f, self.sigs);
                self.note(found.shows, found.by);
            }
        }
    }

    /// What the compiler knows by name.
    fn builtin(&mut self, n: &'n Node, name: &str) {
        let first = n.kids.first();
        match name {
            "format" | "to_string" | "assert_eq" => {
                let is_plain = |k: &Node| k.kind == Kind::Str || self.is_plain(k);
                match n.kids.iter().all(is_plain) {
                    true if name == "assert_eq" => self.note(Shows::End, n),
                    true => {}
                    false => self.note(Shows::More, n),
                }
            }
            "panic" | "assert" => self.note(Shows::End, n),
            "len" => {
                let ty = first.and_then(|k| k.ty.get());
                if ty.is_none_or(|t| matches!(t.target(), Ty::Named("iter", _))) {
                    self.note(Shows::End, n);
                }
            }
            // How many owners a value has can be asked for.
            "clone" => {
                let owners = |ty: Ty| self.sigs.has_owners(ty).is_some();
                let ty = first.and_then(|k| k.ty.get());
                if ty.is_none_or(|ty| owners(ty) || !is_plain(ty, self.sigs)) {
                    self.note(Shows::More, n);
                }
            }
            _ if number_type(name).is_some() => match first.and_then(|k| k.ty.get()) {
                Some(Ty::String | BIG) => self.note(Shows::End, n),
                Some(ty) if ty.target().is_scalar() || ty.is_wide() => {}
                _ => self.note(Shows::More, n),
            },
            _ => self.note(Shows::More, n),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::Os;
    use crate::prelude::{library, project};

    /// What functions that are trusted here do that could end the program, each looked at: the
    /// index is one they worked out themselves, the divisor was compared with 0 before, and what
    /// they call with a place to blame gets what it can deal with.
    const LOOKED_AT: &str = include_str!("plain.txt");

    /// What the text of a function does that can end the program.
    fn risks(n: &Node, sigs: &Signatures, found: &mut Vec<String>) {
        match (n.kind, n.target.get()) {
            (Kind::Call, Some(Ty::Named(full, _))) => match sigs.function(full) {
                Some(sig) if sig.wants_place || sig.never => found.push(format!("calls {full}")),
                Some(_) => {}
                None if matches!(last_part(full), "panic" | "assert" | "exit" | "print") => {
                    found.push(format!("calls {}", last_part(full)));
                }
                None => {}
            },
            (Kind::Index, _) => {
                let at = crate::printer::print_snippet(&n.kids[1]);
                found.push(format!("takes [{at}]"));
            }
            (Kind::Binary, _)
                if matches!(&*n.val, "/" | "%")
                    && n.kids[1].kind != Kind::Int
                    && !matches!(n.ty.get(), Some(Ty::F64 | Ty::F32)) =>
            {
                let by = crate::printer::print_snippet(&n.kids[1]);
                found.push(format!("divides by {by}"));
            }
            _ => {}
        }
        for k in &n.kids {
            risks(k, sigs, found);
        }
    }

    #[test]
    fn what_is_trusted_in_the_library_was_looked_at() {
        let whole = project(Os::Windows).expect("the library parses");
        let library = library(Os::Windows).expect("the library loads");
        let mut lines = Vec::new();
        for item in whole.items.iter().filter(|i| i.kind == Kind::Fn) {
            // The other short numbers have the text of `u32`.
            let module = item.val.split("::").nth(1).unwrap_or("");
            let is_same = ["u8", "u16", "i8", "i16", "i32"].contains(&module);
            if is_same || of_library(&item.val, &library.sigs) != Shows::Nothing {
                continue;
            }
            let item = library.function(&item.val).expect("it is read");
            let item = item.expect("it is there");
            let mut found = Vec::new();
            risks(&item.kids[3], &library.sigs, &mut found);
            found.sort();
            found.dedup();
            lines.extend(found.iter().map(|what| format!("{} {what}", item.val)));
        }
        let known: Vec<&str> = LOOKED_AT.lines().collect();
        let new: Vec<&String> = lines
            .iter()
            .filter(|l| !known.contains(&l.as_str()))
            .collect();
        assert!(new.is_empty(), "{new:#?}");
        let gone = known.iter().filter(|k| !lines.iter().any(|l| l == *k));
        let gone: Vec<&&str> = gone.collect();
        assert!(gone.is_empty(), "no longer there: {gone:#?}");
    }

    #[test]
    fn functions_with_effects_are_not_trusted() {
        let whole = project(Os::Windows).expect("the library parses");
        let library = library(Os::Windows).expect("the library loads");
        for item in whole.items.iter().filter(|i| i.kind == Kind::Fn) {
            let shows = of_library(&item.val, &library.sigs);
            let sig = library
                .sigs
                .function(&item.val)
                .expect("it has a signature");
            assert!(
                sig.effects.is_empty() || shows == Shows::More,
                "{}",
                item.val
            );
            assert!(!sig.wants_place || shows > Shows::Nothing, "{}", item.val);
        }
        for shared in [
            "cell::set",
            "refcell::borrow_mut",
            "mutex::lock",
            "arc::strong_count",
        ] {
            let full = format!("std::{shared}");
            assert!(library.sigs.function(&full).is_some(), "{full}");
            assert_eq!(of_library(&full, &library.sigs), Shows::More, "{full}");
        }
    }
}
