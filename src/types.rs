//! The types of Graft values and their canonical spelling.
//!
//! A type node in the tree stores its spelling as the node value, so equal types
//! are equal strings and `Ty::parse(ty.name())` is the identity.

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
    /// What the builtin `len` accepts: an array, a slice or text. Never the
    /// type of a value.
    Seq,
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
            Ty::Seq => "an array, slice or text".to_string(),
        }
    }

    pub fn parse(s: &str) -> Option<Ty> {
        match s {
            "i64" => return Some(Ty::I64),
            "bool" => return Some(Ty::Bool),
            "unit" => return Some(Ty::Unit),
            "text" => return Some(Ty::Text),
            _ => {}
        }
        if let Some(inner) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            let (elem, len) = inner.split_once("; ")?;
            return Some(Ty::Arr(Elem::parse(elem)?, len.parse().ok()?));
        }
        if let Some(inner) = s.strip_prefix("&mut [").and_then(|r| r.strip_suffix(']')) {
            return Some(Ty::Slice(Elem::parse(inner)?, true));
        }
        let inner = s.strip_prefix("&[")?.strip_suffix(']')?;
        Some(Ty::Slice(Elem::parse(inner)?, false))
    }

    /// Plain values that can be compared, added up and passed around freely.
    pub fn is_scalar(self) -> bool {
        matches!(self, Ty::I64 | Ty::Bool)
    }

    /// Element type of an array or slice.
    pub fn element(self) -> Option<Elem> {
        match self {
            Ty::Arr(e, _) | Ty::Slice(e, _) => Some(e),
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
            Ty::Arr(Elem::I64, 1),
            Ty::Arr(Elem::Bool, 4096),
            Ty::Slice(Elem::I64, false),
            Ty::Slice(Elem::Bool, true),
        ];
        for t in all {
            assert_eq!(Ty::parse(&t.name()), Some(t), "{}", t.name());
        }
        for bad in [
            "",
            "f64",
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
