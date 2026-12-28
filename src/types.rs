//! The types of Graft values and their canonical spelling.
//!
//! A type node in the tree stores its spelling as the node value, so equal types
//! are equal strings and `Ty::parse(ty.name())` is the identity.

use std::collections::HashSet;
use std::hash::Hash;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

/// Type names the language defines, which a declaration may not reuse.
pub const BUILTIN_TYPES: &[&str] = &["i64", "bool", "text", "unit", "vec", "string"];

/// The one shared copy of `value`, so `Ty` can stay `Copy`. The sets only grow
/// by distinct names and types, which are few and small.
fn shared<T: ?Sized + Eq + Hash + 'static>(
    set: &'static OnceLock<Mutex<HashSet<&'static T>>>,
    value: &T,
    leak: impl FnOnce(&T) -> &'static T,
) -> &'static T {
    let mut known = set
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(&found) = known.get(value) {
        return found;
    }
    let leaked = leak(value);
    known.insert(leaked);
    leaked
}

/// The shared copy of a name.
pub fn intern(name: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    shared(&NAMES, name, |n| Box::leak(n.to_string().into_boxed_str()))
}

fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ty {
    I64,
    Bool,
    Unit,
    /// Immutable string; a pointer to `{len, bytes}` in read-only data.
    Text,
    /// `[T; N]`: lives in the frame of the function that declares it.
    Arr(&'static Ty, u32),
    /// `&[T]` / `&mut [T]` (the flag is mutability): a borrow of the elements of
    /// an array or a vec that lives in a caller's frame. Only parameters have
    /// this type.
    Slice(&'static Ty, bool),
    /// A declared type, by name. Whether the name exists is for the checker to say.
    Named(&'static str, &'static [Ty]),
    /// A growable array on the heap, owned by one variable at a time. The value
    /// is the address of an object `{len, elems}`, so a borrow of its elements is
    /// the very same value.
    Vec(&'static Ty),
    /// `string`: owned, growable bytes on the heap, with one owner at a time.
    /// The value is the address of an object `{len, bytes}`, the layout of `text`.
    String,
    /// `&T` / `&mut T`: a borrow of one value.
    Ref(&'static Ty, bool),
    /// What the builtin `len` accepts: an array, a slice, a vec, a string or
    /// text. Never the type of a value.
    Seq,
    /// What `print_text` and `byte_at` accept: text, a string or a borrow of
    /// one. Never the type of a value.
    Reader,
}

/// `&string`, the read-only borrow of a string.
pub const STR_REF: Ty = Ty::Ref(&Ty::String, false);

impl Ty {
    /// The shared copy of this type, to build other types from.
    pub fn leak(self) -> &'static Ty {
        static TYPES: OnceLock<Mutex<HashSet<&'static Ty>>> = OnceLock::new();
        match self {
            Ty::I64 => &Ty::I64,
            Ty::Bool => &Ty::Bool,
            Ty::Unit => &Ty::Unit,
            Ty::Text => &Ty::Text,
            Ty::String => &Ty::String,
            _ => shared(&TYPES, &self, |t| Box::leak(Box::new(*t))),
        }
    }

    /// The shared copy of a list of types.
    pub fn leak_all(types: &[Ty]) -> &'static [Ty] {
        static LISTS: OnceLock<Mutex<HashSet<&'static [Ty]>>> = OnceLock::new();
        if types.is_empty() {
            return &[];
        }
        shared(&LISTS, types, |t| Box::leak(t.to_vec().into_boxed_slice()))
    }

    /// The declared type called `name`, without type arguments.
    pub fn named(name: &str) -> Ty {
        Ty::Named(intern(name), &[])
    }

    pub fn name(self) -> String {
        match self {
            Ty::I64 => "i64".to_string(),
            Ty::Bool => "bool".to_string(),
            Ty::Unit => "unit".to_string(),
            Ty::Text => "text".to_string(),
            Ty::Arr(e, n) => format!("[{}; {n}]", e.name()),
            Ty::Slice(e, true) => format!("&mut [{}]", e.name()),
            Ty::Slice(e, false) => format!("&[{}]", e.name()),
            Ty::Named(name, []) => name.to_string(),
            Ty::Named(name, args) => {
                let args: Vec<String> = args.iter().map(|a| a.name()).collect();
                format!("{name}<{}>", args.join(", "))
            }
            Ty::Vec(_) => "vec".to_string(),
            Ty::String => "string".to_string(),
            Ty::Ref(t, true) => format!("&mut {}", t.name()),
            Ty::Ref(t, false) => format!("&{}", t.name()),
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
            "vec" => return Some(Ty::Vec(&Ty::I64)),
            "string" => return Some(Ty::String),
            "&string" => return Some(STR_REF),
            _ => {}
        }
        let element = |s: &str| Ty::parse(s).filter(|t| t.is_scalar()).map(Ty::leak);
        if let Some(inner) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            let (elem, len) = inner.split_once("; ")?;
            return Some(Ty::Arr(element(elem)?, len.parse().ok()?));
        }
        if let Some(inner) = s.strip_prefix("&mut [").and_then(|r| r.strip_suffix(']')) {
            return Some(Ty::Slice(element(inner)?, true));
        }
        if let Some(inner) = s.strip_prefix("&[") {
            let inner = inner.strip_suffix(']')?;
            return Some(Ty::Slice(element(inner)?, false));
        }
        is_name(s).then(|| Ty::named(s))
    }

    /// Plain values that can be compared, added up and passed around freely.
    pub fn is_scalar(self) -> bool {
        matches!(self, Ty::I64 | Ty::Bool)
    }

    /// Values that have exactly one owner, which frees them: moving the variable
    /// that holds one is how it is passed on.
    pub fn is_owned(self) -> bool {
        matches!(self, Ty::Vec(_) | Ty::String)
    }

    /// Element type of an array, slice or vec.
    pub fn element(self) -> Option<Ty> {
        match self {
            Ty::Arr(e, _) | Ty::Slice(e, _) | Ty::Vec(e) => Some(*e),
            _ => None,
        }
    }
}

/// The type the checker found for an expression, kept in its node. The tree is
/// shared while functions are checked side by side, hence the atomic: only the
/// one thread that checks a function writes to its nodes.
#[derive(Default)]
pub struct TyNote(AtomicPtr<Ty>);

impl TyNote {
    pub fn set(&self, ty: Ty) {
        self.0
            .store(std::ptr::from_ref(ty.leak()).cast_mut(), Ordering::Relaxed);
    }

    pub fn get(&self) -> Option<Ty> {
        let p = self.0.load(Ordering::Relaxed);
        // SAFETY: the pointer is null or came from `Ty::leak`, which returns
        // references that live for the whole process and are never written to.
        unsafe { p.as_ref() }.copied()
    }
}

impl Clone for TyNote {
    fn clone(&self) -> TyNote {
        TyNote(AtomicPtr::new(self.0.load(Ordering::Relaxed)))
    }
}

impl std::fmt::Debug for TyNote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.get() {
            Some(t) => f.write_str(&t.name()),
            None => f.write_str("?"),
        }
    }
}

/// The line a node starts on, kept in the node like [`TyNote`].
#[derive(Default, Debug)]
pub struct LineNote(AtomicU32);

impl LineNote {
    pub fn set(&self, line: u32) {
        self.0.store(line, Ordering::Relaxed);
    }

    pub fn get(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }
}

impl Clone for LineNote {
    fn clone(&self) -> LineNote {
        LineNote(AtomicU32::new(self.get()))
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
            Ty::Vec(&Ty::I64),
            Ty::String,
            STR_REF,
            Ty::Arr(&Ty::I64, 1),
            Ty::Arr(&Ty::Bool, 4096),
            Ty::Slice(&Ty::I64, false),
            Ty::Slice(&Ty::Bool, true),
            Ty::named("Pt"),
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

    #[test]
    fn a_note_keeps_the_last_type_written_and_survives_a_clone() {
        let note = TyNote::default();
        assert_eq!(note.get(), None);
        note.set(Ty::I64);
        note.set(Ty::Slice(&Ty::Bool, true));
        assert_eq!(note.clone().get(), Some(Ty::Slice(&Ty::Bool, true)));
    }
}
