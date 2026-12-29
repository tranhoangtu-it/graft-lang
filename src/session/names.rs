//! Which item bears which name, and which names an item mentions.

use std::collections::HashMap;

use crate::ast::{Kind, Node};
use crate::defs::{last_part, without_types};
use crate::hash::Hasher;

/// The position a function reference stands for: a name (its first
/// definition) or `#N`, the function at position N. `#` cannot occur in a name,
/// and by position is the only way to reach the second of two functions that
/// share one.
pub(super) fn resolve(names: &Names, count: usize, name: &str) -> Option<usize> {
    match name.strip_prefix('#') {
        Some(n) => n.parse::<usize>().ok().filter(|&i| i < count),
        None => names.first(name),
    }
}

/// The hash of a function name as it is written anywhere: `json::parse`, `parse` and
/// `.parse` can all mean the same function.
pub(super) fn name_hash(name: &str) -> u64 {
    let mut h = Hasher::new();
    let (name, _) = without_types(name);
    h.write_str(last_part(name.trim_start_matches('.')));
    h.finish()
}

/// The hashes by which items mention a function of this name. One that makes a value of a type
/// of something else, such as `AppError::from_text`, is meant by `?`, `x.into()`,
/// `AppError::from(x)` and `x.try_into()` as well.
pub(super) fn mentions_of(name: &str) -> Vec<u64> {
    let function = last_part(name);
    let implied: &[&str] = match function {
        "try_from" => &["try_into"],
        f if f == "from" || f.starts_with("from_") => &["?", "into", "from"],
        _ => &[],
    };
    let all = std::iter::once(&function).chain(implied);
    all.map(|n| name_hash(n)).collect()
}

/// `implied` are names that it does not mention itself.
pub(super) fn called_names(f: &Node, implied: &[String]) -> Vec<u64> {
    fn walk(n: &Node, out: &mut Vec<u64>) {
        if matches!(n.kind, Kind::Call | Kind::Var) {
            out.push(name_hash(&n.val));
        }
        if n.kind == Kind::Try {
            out.push(name_hash("?"));
        }
        for k in &n.kids {
            walk(k, out);
        }
    }
    let mut out = Vec::new();
    walk(f, &mut out);
    out.extend(implied.iter().map(|name| name_hash(name)));
    out.sort_unstable();
    out.dedup();
    out
}

/// Function name to the position of every function that bears it, in order.
/// The first one is the definition calls resolve to; the rest are duplicates.
#[derive(Default)]
pub(super) struct Names(HashMap<String, Vec<usize>>);

impl Names {
    pub(super) fn build(items: &[Node]) -> Names {
        let mut map: HashMap<String, Vec<usize>> = HashMap::with_capacity(items.len());
        for (i, f) in items.iter().enumerate() {
            map.entry(f.val.clone()).or_default().push(i);
        }
        Names(map)
    }

    pub(super) fn positions(&self, name: &str) -> &[usize] {
        self.0.get(name).map_or(&[], Vec::as_slice)
    }

    pub(super) fn first(&self, name: &str) -> Option<usize> {
        self.positions(name).first().copied()
    }

    pub(super) fn add(&mut self, name: &str, at: usize) {
        let v = self.0.entry(name.to_string()).or_default();
        let k = v.partition_point(|&p| p < at);
        v.insert(k, at);
    }

    pub(super) fn drop_position(&mut self, name: &str, at: usize) {
        if let Some(v) = self.0.get_mut(name) {
            v.retain(|&p| p != at);
            if v.is_empty() {
                self.0.remove(name);
            }
        }
    }

    /// A function was inserted at `at`: everything from there on moves up.
    /// Nothing does when it went to the end.
    pub(super) fn insert_function(&mut self, name: &str, at: usize, at_end: bool) {
        if !at_end {
            for p in self.0.values_mut().flatten().filter(|p| **p >= at) {
                *p += 1;
            }
        }
        self.add(name, at);
    }

    /// The function at `at` was removed: everything after it moves down.
    /// Nothing does when it was the last one.
    pub(super) fn remove_function(&mut self, name: &str, at: usize, was_last: bool) {
        self.drop_position(name, at);
        if !was_last {
            for p in self.0.values_mut().flatten().filter(|p| **p > at) {
                *p -= 1;
            }
        }
    }

    pub(super) fn rename(&mut self, from: &str, to: &str, at: usize) {
        self.drop_position(from, at);
        self.add(to, at);
    }
}
