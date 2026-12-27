//! The types of Graft values and their canonical spelling.
//!
//! A type node in the tree stores its spelling as the node value, so equal types
//! are equal strings and `Ty::parse(ty.name())` is the identity.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

/// Builtin type names a struct may not reuse.
pub const BUILTIN_TYPES: &[&str] = &["i64", "bool", "text", "unit", "vec", "string"];

/// One shared copy of every struct name seen so far, so `Ty` can stay `Copy`.
/// The set only grows by distinct names, which are few and short.
pub fn intern(name: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(&known) = names.get(name) {
        return known;
    }
    let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
    names.insert(leaked);
    leaked
}

fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Elem {
    I64,
    Bool,
}

impl Elem {
    pub fn name(self) -> &'static str {
        match self {
            Elem::I64 => "i64",
            Elem::Bool => "bool",
        }
    }

    pub fn ty(self) -> Ty {
        match self {
            Elem::I64 => Ty::I64,
            Elem::Bool => Ty::Bool,
        }
    }

    fn parse(s: &str) -> Option<Elem> {
        match s {
            "i64" => Some(Elem::I64),
            "bool" => Some(Elem::Bool),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ty {
    I64,
    Bool,
    Unit,
    /// Immutable string; a pointer to `{len, bytes}` in read-only data.
    Text,
    /// `[T; N]`: lives in the frame of the function that declares it.
    Arr(Elem, u32),
    /// `&[T]` / `&mut [T]` (the flag is mutability): a borrow of an array that
    /// lives in a caller's frame. Only parameters have this type.
    Slice(Elem, bool),
    /// A struct, by name. Whether the name is declared is for the checker to say.
    Struct(&'static str),
    /// `vec`: a growable array of `i64` on the heap, owned by one variable at a
    /// time. The value is the address of an object `{len, elems}`, so a borrow of
    /// it is the very same value as a slice.
    Vec,
    /// `string`: owned, growable bytes on the heap, with one owner at a time.
    /// The value is the address of an object `{len, bytes}`, the layout of `text`.
    String,
    /// `&string`: a read-only borrow of a `string`. Like `&[T]` it is only the
    /// type of a parameter, so it can neither be kept nor returned; it is not
    /// `text` for that reason.
    StrRef,
    /// What the builtin `len` accepts: an array, a slice, a vec, a string or
    /// text. Never the type of a value.
    Seq,
    /// What `print_text` and `byte_at` accept: text, a string or a borrow of
    /// one. Never the type of a value.
    Reader,
}

impl Ty {
    pub fn name(self) -> String {
        match self {
            Ty::I64 => "i64".to_string(),
            Ty::Bool => "bool".to_string(),
            Ty::Unit => "unit".to_string(),
            Ty::Text => "text".to_string(),
            Ty::Arr(e, n) => format!("[{}; {n}]", e.name()),
            Ty::Slice(e, true) => format!("&mut [{}]", e.name()),
            Ty::Slice(e, false) => format!("&[{}]", e.name()),
            Ty::Struct(name) => name.to_string(),
            Ty::Vec => "vec".to_string(),
            Ty::String => "string".to_string(),
            Ty::StrRef => "&string".to_string(),
            Ty::Seq => "an array, slice, vec, string or text".to_string(),
            Ty::Reader => "text or a string".to_string(),
        }
    }

    pub fn parse(s: &str) -> Option<Ty> {
        match s {
            "i64" => return Some(Ty::I64),
            "bool" => return Some(Ty::Bool),
            "unit" => return Some(Ty::Unit),
            "text" => return Some(Ty::Text),
            "vec" => return Some(Ty::Vec),
            "string" => return Some(Ty::String),
            "&string" => return Some(Ty::StrRef),
            _ => {}
        }
        if let Some(inner) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            let (elem, len) = inner.split_once("; ")?;
            return Some(Ty::Arr(Elem::parse(elem)?, len.parse().ok()?));
        }
        if let Some(inner) = s.strip_prefix("&mut [").and_then(|r| r.strip_suffix(']')) {
            return Some(Ty::Slice(Elem::parse(inner)?, true));
        }
        if let Some(inner) = s.strip_prefix("&[") {
            let inner = inner.strip_suffix(']')?;
            return Some(Ty::Slice(Elem::parse(inner)?, false));
        }
        is_name(s).then(|| Ty::Struct(intern(s)))
    }

    /// Plain values that can be compared, added up and passed around freely.
    pub fn is_scalar(self) -> bool {
        matches!(self, Ty::I64 | Ty::Bool)
    }

    /// Values that have exactly one owner, which frees them: moving the variable
    /// that holds one is how it is passed on.
    pub fn is_owned(self) -> bool {
        matches!(self, Ty::Vec | Ty::String)
    }

    /// Element type of an array, slice or vec.
    pub fn element(self) -> Option<Elem> {
        match self {
            Ty::Arr(e, _) | Ty::Slice(e, _) => Some(e),
            Ty::Vec => Some(Elem::I64),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_parse_back_to_the_same_type() {
        let all = [
            Ty::I64,
            Ty::Bool,
            Ty::Unit,
            Ty::Text,
            Ty::Vec,
            Ty::String,
            Ty::StrRef,
            Ty::Arr(Elem::I64, 1),
            Ty::Arr(Elem::Bool, 4096),
            Ty::Slice(Elem::I64, false),
            Ty::Slice(Elem::Bool, true),
            Ty::Struct(intern("Pt")),
        ];
        for t in all {
            assert_eq!(Ty::parse(&t.name()), Some(t), "{}", t.name());
        }
        assert_eq!(intern("Pt").as_ptr(), intern("Pt").as_ptr());
        for bad in [
            "",
            "a.b",
            "1x",
            "[Pt; 2]",
            "[i64]",
            "[i64; x]",
            "[text; 2]",
            "&text",
            "&mut [text]",
        ] {
            assert_eq!(Ty::parse(bad), None, "{bad}");
        }
    }
}
