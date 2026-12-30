//! Code that exists because a program uses it: functions of the library, functions
//! with type parameters for the types they are used with, and what the compiler
//! writes for a type itself, such as how to free or compare its values.

use crate::types::{is_tuple, Ty, BUILTIN_TYPES};

/// What the compiler writes for a type.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Glue {
    /// Frees everything a value owns.
    Drop,
    /// Frees the elements of a `vec` from an address on, and the list itself.
    DropRest,
    Clone,
    /// 1 when two values are equal.
    Equal,
    /// Negative, 0 or positive, for two values in order.
    Order,
    Hash,
    /// Writes what a value gives to a hasher at the end of a string, see `hasher.gft`.
    Feed,
    /// Writes a value the way `print` does at the end of a string.
    Show,
    /// Writes a struct or an enum as JSON at the end of a string.
    Json,
    /// Reads a struct or an enum from a JSON value.
    Read,
    /// Runs a function that returns a `result<unit, E>` for this `E` and ends the
    /// program with the error, if there is one.
    Start(&'static str),
    /// Writes a value at the end of a string, as part of another value or not.
    Say(bool),
    /// Calls the function of this name, which takes the value over, for one in a heap cell.
    Taken(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Instance {
    /// A function by its full name, with its type arguments.
    Fn(&'static str, &'static [Ty]),
    Glue(Glue, Ty),
    /// The read-only data that a word of a constant is the address of: a large list that
    /// several functions use.
    Table(&'static str, usize),
    /// The table that comes with a value of the first type where it goes as the second, a
    /// `dyn`.
    Object(Ty, Ty),
}

impl Instance {
    /// Whether one of its types is made of more than `limit` types.
    pub fn is_larger_than(self, limit: usize) -> bool {
        match self {
            Instance::Fn(_, args) => args.iter().any(|a| a.is_larger_than(limit)),
            Instance::Glue(_, ty) => ty.is_larger_than(limit),
            Instance::Table(..) => false,
            Instance::Object(ty, of) => ty.is_larger_than(limit) || of.is_larger_than(limit),
        }
    }

    /// The name the linker knows it by. No function of a program can have one like
    /// it: a name is followed by its type arguments, glue has a space in it.
    pub fn symbol(self) -> String {
        match self {
            Instance::Fn(name, []) => name.to_string(),
            Instance::Fn(name, args) => {
                let args: Vec<String> = args.iter().map(|a| a.name()).collect();
                format!("{name}<{}>", args.join(", "))
            }
            Instance::Glue(glue, ty) => {
                let what = match glue {
                    Glue::Drop => "drop",
                    Glue::DropRest => "drop the rest of",
                    Glue::Clone => "clone",
                    Glue::Equal => "equal",
                    Glue::Order => "order",
                    Glue::Hash => "hash",
                    Glue::Feed => "feed",
                    Glue::Show => "show",
                    Glue::Json => "write json of",
                    Glue::Read => "read json of",
                    Glue::Start(f) => return format!("start {f} {}", ty.name()),
                    Glue::Say(true) => "say inside",
                    Glue::Say(false) => "say",
                    Glue::Taken(f) => return format!("taken {f} {}", ty.name()),
                };
                format!("{what} {}", ty.name())
            }
            Instance::Table(name, word) => format!("table {word} of {name}"),
            Instance::Object(ty, of) => format!("{} as {}", ty.name(), of.name()),
        }
    }

    /// Whether it is the same in every program: it belongs to the library and
    /// mentions none of the types a program declares.
    pub fn is_shared(self) -> bool {
        let is_known = |n: &str| BUILTIN_TYPES.contains(&n) || is_tuple(n);
        let own = |t: Ty| {
            t.any(&mut |t| match t {
                Ty::Named(n, _) => !is_known(n),
                t => matches!(t, Ty::Dyn(..)),
            })
        };
        let library = |name: &str| {
            name.starts_with(crate::defs::RESERVED_PREFIX)
                || name.split("::").next() == Some(crate::defs::LIBRARY)
        };
        match self {
            Instance::Fn(name, args) => library(name) && !args.iter().any(|a| own(*a)),
            Instance::Table(name, _) => library(name),
            Instance::Glue(Glue::Start(_) | Glue::Taken(_), _) | Instance::Object(..) => false,
            Instance::Glue(_, ty) => !own(ty),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_tell_instances_apart() {
        let push = Instance::Fn("std::vec::push", Ty::leak_all(&[Ty::Vec(&Ty::I64)]));
        assert_eq!(push.symbol(), "std::vec::push<vec<i64>>");
        assert_eq!(Instance::Fn("__end", &[]).symbol(), "__end");
        let own = Ty::named("Pt");
        assert_eq!(Instance::Glue(Glue::Drop, own).symbol(), "drop Pt");
        assert!(push.is_shared() && !Instance::Glue(Glue::Show, Ty::Vec(own.leak())).is_shared());
        assert!(!Instance::Fn("largest", Ty::leak_all(&[Ty::I64])).is_shared());
    }
}
