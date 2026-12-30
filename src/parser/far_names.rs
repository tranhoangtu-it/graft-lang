//! What the modules of a project declare and pass on, as far as one file has to know it of the
//! others: for `use shapes::*;` and for a name that `pub use circle::Circle;` in `shapes` gives.
//! Most projects have neither, and then nothing is looked for.

use std::collections::HashMap;

use super::nested::{exported, Exported};

/// How many times a name can be passed on.
const MAX_STEPS: usize = 8;

#[derive(Debug, Default, PartialEq)]
struct Names {
    /// What the module declares: the variants of an enum, nothing for the rest.
    own: HashMap<String, Vec<String>>,
    /// The names it passes on, with their paths as they are written there; `*` for all.
    passed_on: Vec<(String, Vec<String>)>,
}

/// The names of all modules of a project, by the full names of the modules.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct FarNames {
    modules: HashMap<String, Names>,
}

/// Whether a line imports all there is in something, or passes on what it imports.
fn needs_others(line: &str) -> bool {
    let line = line.trim_start();
    let rest = match line.strip_prefix("pub") {
        Some(rest) if rest.starts_with('(') => rest.split_once(')').map_or("", |(_, r)| r),
        Some(rest) => rest,
        None => line,
    };
    let Some(path) = rest.trim_start().strip_prefix("use ") else {
        return false;
    };
    let is_other = !["std::", "core::", "super::*"]
        .iter()
        .any(|of| path.starts_with(of));
    is_other && (line.starts_with("pub") || path.contains('*'))
}

impl FarNames {
    /// Of the files with these texts and modules.
    pub(crate) fn of<'t>(files: impl Iterator<Item = (&'t str, &'t str)> + Clone) -> FarNames {
        let mut all = FarNames::default();
        let mut lines = files.clone().flat_map(|(text, _)| text.lines());
        if files.clone().count() < 2 || !lines.any(needs_others) {
            return all;
        }
        for (text, file) in files {
            for Exported {
                module,
                own,
                passed_on,
            } in exported(text, file)
            {
                let names = all.modules.entry(module).or_default();
                names.own.extend(own);
                names.passed_on.extend(passed_on);
            }
        }
        all
    }

    pub(super) fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// All that is declared or passed on anywhere.
    pub(super) fn names(&self) -> impl Iterator<Item = &String> {
        let modules = self.modules.values();
        modules.flat_map(|m| m.own.keys().chain(m.passed_on.iter().map(|(name, _)| name)))
    }

    pub(super) fn has_module(&self, path: &[String]) -> bool {
        self.modules.contains_key(&path.join("::"))
    }

    /// Whether all names of what this leads to are known: a module or an enum.
    pub(super) fn has_all_of(&self, path: &[String]) -> bool {
        self.has_module(path) || self.variants(path).is_some()
    }

    fn variants(&self, path: &[String]) -> Option<&Vec<String>> {
        let (name, module) = path.split_last()?;
        let variants = self.modules.get(&module.join("::"))?.own.get(name)?;
        Some(variants).filter(|all| !all.is_empty())
    }

    /// Where what `path` leads to is declared, seen from the root; none if no module has it.
    pub(super) fn find(&self, path: &[String]) -> Option<Vec<String>> {
        self.follow(path, MAX_STEPS)
    }

    fn follow(&self, path: &[String], steps: usize) -> Option<Vec<String>> {
        let steps = steps.checked_sub(1)?;
        // The longest part of the path that is a module says where to look.
        let cut = (0..path.len())
            .rev()
            .find(|cut| self.has_module(&path[..*cut]))?;
        let from = &path[..cut];
        let names = self.modules.get(&from.join("::"))?;
        let (name, rest) = path[cut..].split_first()?;
        if names.own.contains_key(name) {
            return Some(path.to_vec());
        }
        let go_on = |given: &[String]| {
            leads(from, given).into_iter().find_map(|mut whole| {
                whole.extend_from_slice(rest);
                self.follow(&whole, steps)
            })
        };
        let mut single = names.passed_on.iter().filter(|(given, _)| given == name);
        if let Some(found) = single.find_map(|(_, path)| go_on(path)) {
            return Some(found);
        }
        let all = names.passed_on.iter().filter(|(given, _)| given == "*");
        let mut all = all.flat_map(|(_, path)| leads(from, path));
        all.find_map(|mut whole| {
            let is_variant = self.variants(&whole).map(|all| all.contains(name));
            let is_module = self.has_module(&whole);
            whole.push(name.clone());
            whole.extend_from_slice(rest);
            match is_variant {
                Some(is_one) => is_one.then_some(whole),
                None if is_module => self.follow(&whole, steps),
                None => None,
            }
        })
    }
}

/// The full paths that `path` can mean in the module `from`, best first.
fn leads(from: &[String], path: &[String]) -> Vec<Vec<String>> {
    let mut base = from.to_vec();
    let mut is_from_here = false;
    let mut rest = path;
    while let Some((first, more)) = rest.split_first() {
        match first.as_str() {
            "crate" => base.clear(),
            "self" => {}
            "super" => {
                base.pop();
            }
            _ => break,
        }
        is_from_here = true;
        rest = more;
    }
    let inside = [base, rest.to_vec()].concat();
    match is_from_here {
        true => vec![inside],
        false => vec![inside, path.to_vec()],
    }
}

#[cfg(test)]
mod tests {
    use super::FarNames;

    #[test]
    fn a_name_is_followed_to_where_it_is_declared() {
        let files = [
            ("mod shapes;\nuse shapes::*;\nfn main() {}", ""),
            (
                "mod circle;\npub use circle::Circle;\npub use self::kinds::*;\npub fn unit() {}\nmod kinds { pub enum Kind { Round } pub use super::circle::area as size; }",
                "shapes",
            ),
            ("pub struct Circle;\npub fn area() {}\nuse super::*;", "shapes::circle"),
        ];
        let names = FarNames::of(files.into_iter());
        let find = |path: &str| {
            let path: Vec<String> = path.split("::").map(str::to_string).collect();
            names.find(&path).map(|p| p.join("::"))
        };
        for (path, want) in [
            ("shapes::unit", Some("shapes::unit")),
            ("shapes::Circle::new", Some("shapes::circle::Circle::new")),
            ("shapes::Kind::Round", Some("shapes::kinds::Kind::Round")),
            ("shapes::size", Some("shapes::circle::area")),
            ("shapes::circle::unit", Some("shapes::unit")),
            ("shapes::nothing", None),
        ] {
            assert_eq!(find(path).as_deref(), want, "{path}");
        }
        // What nothing needs is not looked for.
        let plain = [("fn a() {}", ""), ("use super::*;\nfn b() {}", "b")];
        assert!(FarNames::of(plain.into_iter()).is_empty());
    }
}
