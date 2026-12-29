//! `graft.toml`, which a person writes, and `graft.lock`, which `graft` writes.

use std::fs;
use std::path::Path;

use super::toml::{self, quoted, Entry, Section, Value};
use crate::defs::LIBRARY;
use crate::lexer::is_name;
use crate::types::BUILTIN_TYPES;

pub const MANIFEST: &str = "graft.toml";
pub const LOCK: &str = "graft.lock";

/// Which commit of a repository is meant.
#[derive(Debug, Clone, PartialEq)]
pub enum Want {
    /// The one its default branch is at when it is locked.
    Newest,
    Tag(String),
    Branch(String),
    Rev(String),
}

impl Want {
    pub(super) fn key(&self) -> Option<(&'static str, &str)> {
        match self {
            Want::Newest => None,
            Want::Tag(t) => Some(("tag", t)),
            Want::Branch(b) => Some(("branch", b)),
            Want::Rev(r) => Some(("rev", r)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Path(String),
    Git { url: String, want: Want },
}

impl Source {
    /// The right side of its line in `graft.toml`.
    pub(super) fn written(&self) -> String {
        match self {
            Source::Path(p) => format!("{{ path = {} }}", quoted(p)),
            Source::Git { url, want } => match want.key() {
                None => format!("{{ git = {} }}", quoted(url)),
                Some((key, value)) => {
                    format!("{{ git = {}, {key} = {} }}", quoted(url), quoted(value))
                }
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct Dependency {
    pub name: String,
    pub source: Source,
    /// Line of `graft.toml`, from 1.
    pub line: usize,
}

#[derive(Debug)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub dependencies: Vec<Dependency>,
}

/// Names that no package can have: they mean something already in front of `::`.
const TAKEN: [&str; 7] = [
    "core", "alloc", "crate", "super", "main", "string", "consts",
];

/// Why `name` cannot be that of a package. It stands in front of `::` and is part of
/// paths, so it is a plain name of small letters.
pub fn name_problem(name: &str) -> Option<String> {
    let is_plain = name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    let is_taken = name == LIBRARY || TAKEN.contains(&name) || BUILTIN_TYPES.contains(&name);
    (!is_plain || !is_name(name) || is_taken || name.len() > 64).then(|| {
        format!(
            "`{name}` cannot be the name of a package; use small letters, digits and `_`, start with a letter, and take no word of the language"
        )
    })
}

/// A tag or a branch is handed to `git`, which must not take it for an option or for
/// more than one name.
fn reference_problem(text: &str) -> Option<String> {
    let odd = |c: char| c.is_control() || " ~^:?*[\\".contains(c);
    (text.is_empty() || text.starts_with('-') || text.contains("..") || text.chars().any(odd))
        .then(|| format!("`{text}` is no name of a tag or a branch"))
}

pub(super) fn want_problem(want: &Want) -> Option<String> {
    match want {
        Want::Newest => None,
        Want::Tag(t) | Want::Branch(t) => reference_problem(t),
        Want::Rev(r) => {
            let is_commit =
                r.len() >= 7 && r.len() <= 64 && r.bytes().all(|b| b.is_ascii_hexdigit());
            (!is_commit).then(|| format!("`{r}` is no commit: write 7 or more of its digits"))
        }
    }
}

fn texts(table: &[(String, Value)]) -> Result<Vec<(&str, &str)>, String> {
    table
        .iter()
        .map(|(key, value)| match value {
            Value::Text(t) => Ok((key.as_str(), t.as_str())),
            Value::Table(_) => Err(format!("`{key}` is a string")),
        })
        .collect()
}

fn dependency(entry: &Entry) -> Result<Dependency, String> {
    let name = entry.key.clone();
    if let Some(problem) = name_problem(&name) {
        return Err(problem);
    }
    let shape = || {
        format!("`{name}` is written `{name} = {{ path = \"..\" }}` or `{name} = {{ git = \"..\", tag = \"..\" }}`")
    };
    let Value::Table(table) = &entry.value else {
        return Err(shape());
    };
    let (mut path, mut git, mut wants) = (None, None, Vec::new());
    for (key, value) in texts(table)? {
        match key {
            "path" => path = Some(value.to_string()),
            "git" => git = Some(value.to_string()),
            "tag" => wants.push(Want::Tag(value.to_string())),
            "branch" => wants.push(Want::Branch(value.to_string())),
            "rev" => wants.push(Want::Rev(value.to_string())),
            _ => return Err(format!("unknown key `{key}`; {}", shape())),
        }
    }
    if wants.len() > 1 {
        return Err(format!(
            "`{name}` has more than one of `tag`, `branch` and `rev`"
        ));
    }
    let want = wants.pop();
    let source = match (path, git) {
        (Some(path), None) if want.is_none() && !path.is_empty() => Source::Path(path),
        (None, Some(url)) => {
            let want = want.unwrap_or(Want::Newest);
            if let Some(problem) = want_problem(&want) {
                return Err(problem);
            }
            Source::Git { url, want }
        }
        _ => return Err(shape()),
    };
    Ok(Dependency {
        name,
        source,
        line: entry.line,
    })
}

/// The manifest in `text`; an error names the line.
pub(super) fn parse(text: &str) -> Result<Manifest, (usize, String)> {
    let sections = toml::parse(text)?;
    let (mut name, mut version) = (None, None);
    let mut dependencies = Vec::new();
    let mut package_line = 1;
    for section in &sections {
        let wrong_section = (
            section.line,
            format!(
                "unknown section `{}`; there are `[package]` and `[dependencies]`",
                section.name
            ),
        );
        if section.is_list {
            return Err(wrong_section);
        }
        match section.name.as_str() {
            "package" => {
                package_line = section.line;
                for e in &section.entries {
                    let wrong = |what: String| (e.line, what);
                    let Value::Text(value) = &e.value else {
                        return Err(wrong(format!("`{}` is a string", e.key)));
                    };
                    match e.key.as_str() {
                        "name" => match name_problem(value) {
                            Some(problem) => return Err(wrong(problem)),
                            None => name = Some(value.clone()),
                        },
                        "version" => version = Some(value.clone()),
                        "description" | "license" | "repository" => {}
                        key => {
                            return Err(wrong(format!(
                                "unknown key `{key}`; a package has `name`, `version`, `description`, `license` and `repository`"
                            )))
                        }
                    }
                }
            }
            "dependencies" => {
                for e in &section.entries {
                    dependencies.push(dependency(e).map_err(|what| (e.line, what))?);
                }
            }
            _ => return Err(wrong_section),
        }
    }
    let missing = |what: &str| (package_line, format!("`[package]` needs a `{what}`"));
    Ok(Manifest {
        name: name.ok_or_else(|| missing("name"))?,
        version: version.ok_or_else(|| missing("version"))?,
        dependencies,
    })
}

/// Reads the manifest of the package in `folder`.
pub fn read(folder: &Path) -> Result<Manifest, String> {
    let path = folder.join(MANIFEST);
    let shown = super::plain(&path);
    let text = fs::read_to_string(&path).map_err(|e| format!("cannot read `{shown}`: {e}"))?;
    parse(&text).map_err(|(line, what)| format!("{shown}:{line}: {what}"))
}

/// One package a build takes from a repository.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Locked {
    pub name: String,
    /// As `graft.toml` says it, so that a change there is one here.
    pub source: String,
    pub commit: String,
    /// Of the files the build takes.
    pub hash: String,
}

pub(super) fn parse_lock(text: &str) -> Result<Vec<Locked>, (usize, String)> {
    let sections: Vec<Section> = toml::parse(text)?;
    let mut all = Vec::new();
    for section in &sections {
        let get = |key: &str| {
            let found = section.entries.iter().find(|e| e.key == key);
            match found.map(|e| &e.value) {
                Some(Value::Text(t)) => Ok(t.clone()),
                _ => Err((
                    section.line,
                    format!("a package of the lock needs a `{key}`"),
                )),
            }
        };
        if !section.is_list || section.name != "package" {
            return Err((section.line, "only `[[package]]` stands here".to_string()));
        }
        let locked = Locked {
            name: get("name")?,
            source: get("source")?,
            commit: get("commit")?,
            hash: get("hash")?,
        };
        // Both become names of files.
        let is_hex = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_hexdigit());
        if !is_hex(&locked.commit) || !is_hex(&locked.hash) {
            return Err((
                section.line,
                "`commit` and `hash` are hexadecimal".to_string(),
            ));
        }
        all.push(locked);
    }
    Ok(all)
}

pub(super) fn print_lock(all: &[Locked]) -> String {
    let mut out = String::from(
        "# Written by graft: the commit and the content of every git dependency. Keep it with the sources.\n",
    );
    for p in all {
        out.push_str(&format!(
            "\n[[package]]\nname = {}\nsource = {}\ncommit = {}\nhash = {}\n",
            quoted(&p.name),
            quoted(&p.source),
            quoted(&p.commit),
            quoted(&p.hash)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{name_problem, parse, parse_lock, print_lock, Locked, Source, Want};

    #[test]
    fn a_manifest_with_both_kinds_of_dependency() {
        let text = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\na = { path = \"../a\" }\nb = { git = \"https://x/b\", tag = \"v1\" }\n";
        let m = parse(text).expect("parses");
        assert_eq!((m.name.as_str(), m.version.as_str()), ("app", "0.1.0"));
        assert_eq!(m.dependencies[0].source, Source::Path("../a".to_string()));
        let want = Want::Tag("v1".to_string());
        let url = "https://x/b".to_string();
        assert_eq!(m.dependencies[1].source, Source::Git { url, want });
        assert_eq!(
            m.dependencies[1].source.written(),
            "{ git = \"https://x/b\", tag = \"v1\" }"
        );
    }

    #[test]
    fn mistakes_name_their_line() {
        let head = "[package]\nname = \"a\"\nversion = \"1\"\n[dependencies]\n";
        for wrong in [
            "b = \"1.0\"",
            "b = { }",
            "b = { path = \"x\", git = \"y\" }",
            "b = { path = \"x\", tag = \"v\" }",
            "b = { git = \"y\", tag = \"-x\" }",
            "b = { git = \"y\", rev = \"main\" }",
            "b = { git = \"y\", tag = \"a\", branch = \"b\" }",
            "B = { path = \"x\" }",
            "\"../x\" = { path = \"x\" }",
        ] {
            let (line, _) = parse(&format!("{head}{wrong}\n")).expect_err(wrong);
            assert_eq!(line, 5, "{wrong}");
        }
        assert!(parse("[package]\nname = \"a\"\n").is_err());
        assert!(parse("[package]\nname = \"std\"\nversion = \"1\"\n").is_err());
        assert!(parse("[bin]\n").is_err());
    }

    #[test]
    fn names_of_packages() {
        for name in ["a", "lib", "json_2", "my_lib"] {
            assert!(name_problem(name).is_none(), "{name}");
        }
        for name in [
            "", "A", "2a", "_a", "a-b", "a b", "../x", "-x", "/x", "C:\\x", "std", "fn", "vec",
        ] {
            assert!(name_problem(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_lock_reads_back() {
        let all = vec![Locked {
            name: "a".to_string(),
            source: "git+https://x?tag=v1".to_string(),
            commit: "ab12".to_string(),
            hash: "00ff".to_string(),
        }];
        assert_eq!(parse_lock(&print_lock(&all)).expect("parses"), all);
        let outside = print_lock(&all).replace("ab12", "../../x");
        assert!(parse_lock(&outside).is_err());
    }
}
