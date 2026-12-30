//! Where every function of the library is, by its full name. Each run of the compiler makes this
//! table, and a program needs a few dozen of more than two thousand functions, so nothing is
//! copied for it: a name stays where the text of the library has it, in two parts.

use std::sync::OnceLock;

use crate::defs::{Unread, LIBRARY, RESERVED_PREFIX};

/// How many bits a place in the tables has: there are at least twice as many places as
/// functions.
const BITS: u32 = 13;

/// The functions of the library with nothing read of them yet.
#[derive(Default)]
pub(crate) struct Catalog {
    functions: Vec<Unread>,
    /// By the full name: at each place the number of a function, counted from 1, or 0.
    places: Vec<u16>,
    /// By the own name: the last function with one that belongs here, and for each function the
    /// one before it.
    heads: Vec<u16>,
    before: Vec<u16>,
    /// The full names, which are only put together to be shown or looked through.
    names: OnceLock<Vec<String>>,
}

/// A number for a name that spreads the names well. It is never kept or compared with one
/// of another run.
fn mixed(name: &str) -> u64 {
    const FACTOR: u64 = 0x517c_c1b7_2722_0a95;
    let mut out = name.len() as u64;
    for part in name.as_bytes().chunks(8) {
        let mut word = [0; 8];
        word[..part.len()].copy_from_slice(part);
        out = (out.rotate_left(5) ^ u64::from_le_bytes(word)).wrapping_mul(FACTOR);
    }
    out
}

fn place_of_own(name: &str) -> usize {
    (mixed(name) >> (u64::BITS - BITS)) as usize
}

fn place_of(owner: &str, name: &str) -> usize {
    let both = mixed(owner).rotate_left(32) ^ mixed(name);
    (both.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (u64::BITS - BITS)) as usize
}

/// The full name in its two parts, as the functions have them: `vec` and `map` for
/// `std::vec::map`.
fn parts(full: &str) -> Option<(&str, &str)> {
    if full.starts_with(RESERVED_PREFIX) {
        return Some(("", full));
    }
    let inside = full.strip_prefix(LIBRARY)?.strip_prefix("::")?;
    let (owner, name) = inside.rsplit_once("::").unwrap_or(("", inside));
    (!name.starts_with(RESERVED_PREFIX)).then_some((owner, name))
}

impl Catalog {
    pub(crate) fn with_room(count: usize) -> Catalog {
        Catalog {
            functions: Vec::with_capacity(count),
            places: vec![0; 1 << BITS],
            heads: vec![0; 1 << BITS],
            before: Vec::with_capacity(count),
            names: OnceLock::new(),
        }
    }

    pub(crate) fn add(&mut self, function: Unread) {
        let number = self.functions.len() as u16 + 1;
        let mut at = place_of(function.owner, function.name);
        while self.places[at] != 0 {
            at = (at + 1) % self.places.len();
        }
        self.places[at] = number;
        let head = &mut self.heads[place_of_own(function.name)];
        self.before.push(std::mem::replace(head, number));
        self.functions.push(function);
    }

    /// The function with this full name.
    pub(crate) fn get(&self, full: &str) -> Option<&Unread> {
        if self.functions.is_empty() {
            return None;
        }
        let (owner, name) = parts(full)?;
        let mut at = place_of(owner, name);
        loop {
            let number = usize::from(self.places[at]);
            let function = self.functions.get(number.checked_sub(1)?)?;
            if function.name == name && function.owner == owner {
                return Some(function);
            }
            at = (at + 1) % self.places.len();
        }
    }

    /// The kinds of value that have a function of this name, in order: `contains` is there for
    /// `map`, `string` and `vec`.
    pub(crate) fn kinds(&self, name: &str) -> Vec<&'static str> {
        let mut found = Vec::new();
        if self.functions.is_empty() || name.starts_with(RESERVED_PREFIX) {
            return found;
        }
        let mut number = usize::from(self.heads[place_of_own(name)]);
        while let Some(at) = number.checked_sub(1) {
            let function = &self.functions[at];
            if function.name == name && !function.owner.is_empty() {
                found.push(function.owner);
            }
            number = usize::from(self.before[at]);
        }
        found.sort_unstable();
        found
    }

    /// The full names of all functions.
    pub(crate) fn names(&self) -> &[String] {
        self.names
            .get_or_init(|| self.functions.iter().map(Unread::full_name).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_is_found_by_its_full_name_only() {
        let mut catalog = Catalog::with_room(4);
        let texts = [
            ("", "fn print(x: i64) {}"),
            ("", "fn Duration::new(s: i64) -> Duration {}"),
            ("vec", "fn len<T>(v: &[T]) -> usize {}"),
            ("map", "fn len<K, V>(m: &map<K, V>) -> usize {}"),
            ("vec", "fn __room(n: i64) {}"),
        ];
        for (module, text) in texts {
            catalog.add(Unread::new(module, 0, 0, text, None).expect("a function"));
        }
        let found = |full: &str| catalog.get(full).map(Unread::full_name);
        for full in [
            "std::print",
            "std::Duration::new",
            "std::vec::len",
            "std::map::len",
            "__room",
        ] {
            assert_eq!(found(full).as_deref(), Some(full));
        }
        for other in [
            "print",
            "Duration::new",
            "std::len",
            "std::set::len",
            "std::vec::__room",
            "std::__room",
            "std::Duration",
            "",
        ] {
            assert_eq!(found(other), None, "{other}");
        }
        assert_eq!(catalog.kinds("len"), ["map", "vec"]);
        assert_eq!(catalog.kinds("new"), ["Duration"]);
        assert!(catalog.kinds("print").is_empty() && catalog.kinds("__room").is_empty());
        assert_eq!(catalog.names().len(), texts.len());
        assert!(Catalog::default().get("std::print").is_none());
    }
}
