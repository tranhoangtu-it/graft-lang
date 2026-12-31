//! A project is a file, or a directory with a `main.gft`. Every other file beside
//! that is a module: what `json.gft` declares is called `json::parse` from outside.
//! So is a directory, all its files together. A directory with a `main.rs` and no such file is
//! a program in Rust, whose files are read in the same way. A project with a `graft.toml` has these
//! in `src/`, and the files of its packages, each package a module of its name.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::ast::Node;
use crate::defs::LIBRARY;
use crate::diag::{line_col, Diagnostic};
use crate::lexer::{is_name, SyntaxError};
use crate::macros::{self, Written};
use crate::package::{self, Mode};
use crate::parser::{parse_one_of, Beside, ParsedFile};

pub struct SourceFile {
    pub path: String,
    pub text: String,
    /// The module its items are in, empty at the root.
    pub module: String,
    /// For a file of a package, the name runtime errors show it by, as `lib/lib.gft`;
    /// empty for a file of the project itself. Only these are written to.
    pub shown: String,
    /// The way back to the file, if the text is one in which its macros are written out.
    pub written: Option<Box<Written>>,
}

impl SourceFile {
    /// A file of the root module.
    pub fn new(path: impl Into<String>, text: impl Into<String>) -> SourceFile {
        SourceFile {
            path: path.into(),
            text: text.into(),
            module: String::new(),
            shown: String::new(),
            written: None,
        }
    }

    pub fn is_of_package(&self) -> bool {
        !self.shown.is_empty()
    }
}

pub struct Project {
    pub files: Vec<SourceFile>,
    /// All items of all files, in file order. `Node.span.file` indexes `files`.
    pub items: Vec<Node>,
}

/// The names of the packages whose files are among `files`.
pub fn packages_of(files: &[SourceFile]) -> HashSet<String> {
    let of = |f: &SourceFile| f.shown.split_once('/').map(|(name, _)| name.to_string());
    files.iter().filter_map(of).collect()
}

/// The files' names as runtime errors show them: with `/`, and without the
/// directories they all share, so a build does not depend on where it is done. Those of
/// a package are named by the package.
pub fn file_names(files: &[SourceFile]) -> Vec<String> {
    let paths: Vec<String> = files.iter().map(|f| f.path.replace('\\', "/")).collect();
    let folder = |p: &str| p.rfind('/').map_or(0, |i| i + 1);
    let own = || {
        let all = paths.iter().zip(files);
        all.filter(|(_, f)| !f.is_of_package()).map(|(p, _)| p)
    };
    let mut shared = own().next().map_or("", |p| &p[..folder(p)]);
    for p in own() {
        while !p.starts_with(shared) {
            shared = &shared[..folder(&shared[..shared.len() - 1])];
        }
    }
    let skip = shared.len();
    let name = |(p, f): (&String, &SourceFile)| match f.is_of_package() {
        true => f.shown.clone(),
        false => p[skip..].to_string(),
    };
    paths.iter().zip(files).map(name).collect()
}

/// The module of a file by its path from the root of the project, with `/` between
/// the parts: `main.gft` is the root itself, every other file beside it is a module
/// of its own, and all files of a folder together are one.
pub fn module_of_path(path: &str) -> Result<String, String> {
    let (folders, file) = path.rsplit_once('/').unwrap_or(("", path));
    let names: Vec<&str> = match folders {
        "" => vec![file.strip_suffix(".gft").unwrap_or(file)],
        folders => folders.split('/').collect(),
    };
    if folders.is_empty() && names == ["main"] {
        return Ok(String::new());
    }
    let wrong = names.iter().enumerate().find(|(i, n)| {
        let is_type = n.starts_with(|c: char| c.is_ascii_uppercase());
        !is_name(n) || is_type || (*i == 0 && **n == LIBRARY)
    });
    match wrong {
        None => Ok(names.join("::")),
        Some((_, name)) => Err(format!(
            "`{path}` belongs to a module by the name of its {}, but `{name}` cannot be one; use letters, of which the first is a small one, digits and `_`, and not `{LIBRARY}`",
            if folders.is_empty() { "file" } else { "folder" }
        )),
    }
}

/// Refuses a link to a file elsewhere: whoever made the project could have it read, shown
/// in messages and written to. `from_root` is the way from the root to its folder.
fn stays_inside(link: &Path, from_root: &str) -> Result<(), String> {
    let steps = from_root.matches('/').count();
    let root = link.ancestors().nth(steps + 1).unwrap_or(Path::new(""));
    let root = if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    };
    let real =
        |p: &Path| fs::canonicalize(p).map_err(|e| format!("cannot read `{}`: {e}", p.display()));
    if real(link)?.starts_with(real(root)?) {
        return Ok(());
    }
    Err(format!(
        "`{}` is a link to a file outside of the project",
        link.display()
    ))
}

/// Adds the source files in `folder` and below it, each with its path from the root.
pub(crate) fn collect_folder(
    folder: &Path,
    from_root: &str,
    out: &mut Vec<(PathBuf, String)>,
) -> Result<(), String> {
    collect_kind(folder, from_root, "gft", out)
}

fn collect_kind(
    folder: &Path,
    from_root: &str,
    kind: &str,
    out: &mut Vec<(PathBuf, String)>,
) -> Result<(), String> {
    let failed = |e: io::Error| format!("cannot read `{}`: {e}", folder.display());
    let mut files = Vec::new();
    let mut folders = Vec::new();
    for entry in fs::read_dir(folder).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        // A link to a folder is not followed: it could lead back to where we are.
        if entry.file_type().map_err(failed)?.is_dir() {
            if !name.starts_with('.') {
                folders.push((path, format!("{from_root}{name}/")));
            }
        } else if path.extension().is_some_and(|x| x == kind) {
            if entry.file_type().map_err(failed)?.is_symlink() {
                stays_inside(&path, from_root)?;
            }
            files.push((path, format!("{from_root}{name}")));
        }
    }
    files.sort();
    folders.sort();
    out.extend(files);
    for (path, inner) in folders {
        collect_kind(&path, &inner, kind, out)?;
    }
    Ok(())
}

/// The ending of the files of Rust, which are read and never written to.
const RUST: &str = ".rs";

/// The files of a program in Rust: `main.rs` in the folder or in its `src`, and the modules
/// beside it. None if there is no such file.
fn collect_rust(path: &Path) -> Result<Vec<Found>, String> {
    let roots = [path.join("src"), path.to_path_buf()];
    let Some(root) = roots.iter().find(|r| r.join("main.rs").is_file()) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    collect_kind(root, "", "rs", &mut out)?;
    // The programs in `bin` are others.
    let own = out.into_iter().filter(|(_, p)| !p.starts_with("bin/"));
    own.map(|(path, from_root)| {
        // `shapes/circle.rs` is module `shapes::circle`, as is `shapes/circle/mod.rs`.
        let name = from_root.trim_end_matches(RUST);
        let module = match name.trim_end_matches("/mod") {
            "main" => String::new(),
            inside => module_of_path(&format!("{inside}/mod.gft"))?,
        };
        Ok(Found::own(path, module))
    })
    .collect()
}

/// A file of a project: where it is, its module, and its name if a package has it.
struct Found {
    path: PathBuf,
    module: String,
    shown: String,
}

impl Found {
    fn own(path: PathBuf, module: String) -> Found {
        Found {
            path,
            module,
            shown: String::new(),
        }
    }
}

/// The files whose change is a change of the program. Nothing is fetched to find them.
pub(crate) fn source_paths(path: &Path) -> Result<Vec<PathBuf>, String> {
    let found = collect_paths(path, Some(Mode::Offline)).or_else(|_| collect_paths(path, None))?;
    let mut paths: Vec<PathBuf> = found.into_iter().map(|f| f.path).collect();
    if let Some(root) = package::root_of(path) {
        paths.push(root.join(package::MANIFEST));
        paths.push(root.join(package::manifest::LOCK));
    }
    Ok(paths)
}

/// The files of the project in a folder, those of its packages among them: where each is,
/// its module, and its name if a package has it. Nothing is fetched to find them.
pub(crate) fn listed(root: &Path) -> Result<Vec<(PathBuf, String, String)>, String> {
    let found = collect_paths(root, Some(Mode::Offline)).or_else(|_| collect_paths(root, None))?;
    let parts = found.into_iter().map(|f| (f.path, f.module, f.shown));
    Ok(parts.collect())
}

/// The files of the program `path` stands for. With `packages` those of the packages it
/// depends on are among them.
fn collect_paths(path: &Path, packages: Option<Mode>) -> Result<Vec<Found>, String> {
    if let Some(root) = package::root_of(path) {
        return collect_project(&root, packages);
    }
    if path.is_file() {
        return Ok(vec![Found::own(path.to_path_buf(), String::new())]);
    }
    if !path.is_dir() {
        return Err(format!("`{}` is not a file or directory", path.display()));
    }
    let mut out = Vec::new();
    collect_folder(path, "", &mut out)?;
    if out.is_empty() {
        let found = collect_rust(path)?;
        if !found.is_empty() {
            return Ok(found);
        }
        return Err(format!("no .gft files in `{}`", path.display()));
    }
    out.into_iter()
        .map(|(path, from_root)| Ok(Found::own(path, module_of_path(&from_root)?)))
        .collect()
}

/// The same for a folder with a `graft.toml`.
fn collect_project(root: &Path, packages: Option<Mode>) -> Result<Vec<Found>, String> {
    // Paths are shown as they were given, and `./src` says no more than `src`.
    let root = match root.as_os_str() == "." {
        true => Path::new(""),
        false => root,
    };
    // Whether a `lib.gft` is the root or a module of that name is what a package changes.
    let module_in = |from_root: &str| match from_root {
        "lib.gft" => Ok(String::new()),
        other => module_of_path(other),
    };
    let sources = |folder: &Path| {
        let mut out = Vec::new();
        let src = folder.join("src");
        if src.is_dir() {
            collect_folder(&src, "", &mut out)?;
        }
        Ok::<_, String>(out)
    };
    let mut found = Vec::new();
    for (path, from_root) in sources(root)? {
        found.push(Found::own(path, module_in(&from_root)?));
    }
    if found.is_empty() {
        return Err(format!(
            "the project has no .gft files in `{}`",
            root.join("src").display()
        ));
    }
    let Some(mode) = packages else {
        return Ok(found);
    };
    let packages = package::dependencies(root, mode)?;
    for package in &packages {
        let name = &package.name;
        if let Some(own) = found
            .iter()
            .find(|f| f.shown.is_empty() && f.module.split("::").next() == Some(name.as_str()))
        {
            return Err(format!(
                "`{}` is module `{name}`, and there is a package of that name; rename the file or the folder",
                own.path.display()
            ));
        }
        let before = found.len();
        for (path, from_root) in sources(&package.folder)? {
            // Its own program is not part of the one that depends on it.
            if from_root == "main.gft" {
                continue;
            }
            let module = module_in(&from_root).map_err(|e| format!("package `{name}`: {e}"))?;
            let module = match module.as_str() {
                "" => name.clone(),
                inside => format!("{name}::{inside}"),
            };
            found.push(Found {
                path: PathBuf::from(package::plain(&path)),
                module,
                shown: format!("{name}/{from_root}"),
            });
        }
        if found.len() == before {
            return Err(format!(
                "package `{name}` has nothing to offer: it needs a `src/lib.gft`"
            ));
        }
    }
    Ok(found)
}
pub fn syntax_diag(file: &str, text: &str, e: &SyntaxError) -> Diagnostic {
    Diagnostic {
        code: e.code.to_string(),
        message: e.msg.clone(),
        file: file.to_string(),
        start: line_col(text, e.start as usize),
        end: line_col(text, e.end as usize),
        node: String::new(),
        fix: None,
    }
}

pub fn syntax_diags(file: &SourceFile, errors: &[SyntaxError]) -> Vec<Diagnostic> {
    let diag = |e: &SyntaxError| {
        let (start, end, message) = file.place(e.start, e.end, e.msg.clone());
        Diagnostic {
            message,
            start,
            end,
            ..syntax_diag(&file.path, "", e)
        }
    };
    errors.iter().map(diag).collect()
}

/// Files as read plus the parse result of each (kept per file, in file order).
pub struct Loaded {
    pub files: Vec<SourceFile>,
    pub parsed: Vec<Result<ParsedFile, Vec<SyntaxError>>>,
}

/// Reads a source file (a UTF-8 byte-order mark is dropped).
pub fn read_text(path: &Path) -> Result<String, String> {
    let raw =
        fs::read_to_string(path).map_err(|e| format!("cannot read `{}`: {e}", path.display()))?;
    Ok(raw.trim_start_matches('\u{feff}').to_string())
}

/// Replaces the text of all files or of none: what cannot be written shows before the
/// first one is touched, and a crash leaves every file whole.
pub fn write_all(files: &[(String, String)]) -> Result<(), String> {
    struct Pending {
        real: PathBuf,
        new: PathBuf,
        old: Option<Vec<u8>>,
    }
    fn prepare(path: &str, text: &str, pending: &mut Vec<Pending>) -> io::Result<()> {
        // A link stays one: what it leads to is replaced.
        let real = fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
        let known = fs::metadata(&real).ok().map(|m| m.permissions());
        if known.as_ref().is_some_and(fs::Permissions::readonly) {
            return Err(io::Error::other("it is read-only"));
        }
        let name = real.file_name().unwrap_or_default().to_string_lossy();
        let new = real.with_file_name(format!(".{name}.{}.new", std::process::id()));
        let old = fs::read(&real).ok();
        pending.push(Pending {
            real,
            new: new.clone(),
            old,
        });
        fs::write(&new, text)?;
        match known {
            Some(p) => fs::set_permissions(&new, p),
            None => Ok(()),
        }
    }
    if let Some((path, _)) = files.iter().find(|(path, _)| path.ends_with(RUST)) {
        return Err(format!(
            "`{path}` is a file of Rust, which is read and never changed; copy it to a `.gft` file first"
        ));
    }
    let mut pending = Vec::with_capacity(files.len());
    let mut result = Ok(());
    for (path, text) in files {
        result = prepare(path, text, &mut pending)
            .map_err(|e| format!("cannot write `{path}`: {e}; nothing was written"));
        if result.is_err() {
            break;
        }
    }
    let mut replaced = 0;
    while result.is_ok() && replaced < pending.len() {
        let p = &pending[replaced];
        match fs::rename(&p.new, &p.real) {
            Ok(()) => replaced += 1,
            Err(e) => {
                result = Err(format!("cannot write `{}`: {e}", p.real.display()));
            }
        }
    }
    if result.is_err() {
        for (i, p) in pending.iter().enumerate() {
            match &p.old {
                Some(old) if i < replaced => {
                    let _ = fs::write(&p.real, old);
                }
                _ => {
                    let _ = fs::remove_file(&p.new);
                }
            }
        }
    }
    result
}

/// Reads every file, then parses them in parallel (results keep file order).
pub fn read_and_parse(path: &Path) -> Result<Loaded, String> {
    parse_files(collect_paths(path, Some(Mode::Build))?)
}

/// Like `read_and_parse`, without the files of packages: what `graft fmt` rewrites.
pub fn read_and_parse_own(path: &Path) -> Result<Loaded, String> {
    parse_files(collect_paths(path, None)?)
}

/// One thread reads fewer bytes than this before others would have started.
const PARALLEL_MIN: usize = 256 << 10;

/// What the files of a project say to each other.
pub(crate) fn beside_of(files: &[SourceFile]) -> Beside {
    match files {
        [_] => Beside::default(),
        files => Beside::of_files(files.iter().map(|f| (f.text.as_str(), f.module.as_str()))),
    }
}

fn parse_files(found: Vec<Found>) -> Result<Loaded, String> {
    let mut files = Vec::with_capacity(found.len());
    for f in found {
        files.push(SourceFile {
            text: read_text(&f.path)?,
            path: f.path.display().to_string(),
            module: f.module,
            shown: f.shown,
            written: None,
        });
    }
    let wrong = macros::write_out(&mut files);
    let indexed: Vec<(usize, &SourceFile)> = files.iter().enumerate().collect();
    let beside = beside_of(&files);
    let parse =
        |&(i, f): &(usize, &SourceFile)| parse_one_of(&f.text, i as u32, &f.module, &beside);
    let bytes: usize = files.iter().map(|f| f.text.len()).sum();
    let parsed = match bytes < PARALLEL_MIN {
        true => indexed.iter().map(parse).collect(),
        false => crate::par::par_map(&indexed, parse),
    };
    let parsed = with_macros(&files, parsed, wrong);
    Ok(Loaded { files, parsed })
}

/// The files as they were parsed, with what is wrong with their macros instead where something
/// is, and with the lines of the files where these were written out.
pub(crate) fn with_macros(
    files: &[SourceFile],
    parsed: Vec<Result<ParsedFile, Vec<SyntaxError>>>,
    wrong: Vec<Option<SyntaxError>>,
) -> Vec<Result<ParsedFile, Vec<SyntaxError>>> {
    let all = files.iter().zip(parsed).zip(wrong);
    all.map(|((file, parsed), wrong)| {
        if let Some(e) = wrong {
            return Err(vec![e]);
        }
        if let (Some(map), Ok(parsed)) = (&file.written, &parsed) {
            map.number_lines(&parsed.items);
        }
        parsed
    })
    .collect()
}

/// Reads and parses a project. Syntax errors come back as diagnostics (files
/// with errors contribute no functions); `Err` is for I/O problems only.
pub fn load(path: &Path) -> Result<(Project, Vec<Diagnostic>), String> {
    let Loaded { files, parsed } = read_and_parse(path)?;
    let mut items = Vec::new();
    let mut diags = Vec::new();
    for (file, result) in files.iter().zip(parsed) {
        match result {
            Ok(p) => items.extend(p.items),
            Err(all) => diags.extend(syntax_diags(file, &all)),
        }
    }
    Ok((Project { files, items }, diags))
}

#[cfg(test)]
mod tests {
    use super::module_of_path;

    #[test]
    fn files_and_folders_beside_main_are_modules() {
        let module = |p: &str| module_of_path(p).expect("a module");
        assert_eq!(module("main.gft"), "");
        assert_eq!(module("json.gft"), "json");
        assert_eq!(module("json/parse.gft"), "json");
        assert_eq!(module("json/main.gft"), "json");
        assert_eq!(module("net/http/get.gft"), "net::http");
        for wrong in [
            "word-count.gft",
            "match.gft",
            "std.gft",
            "std/a.gft",
            "a b/c.gft",
        ] {
            assert!(module_of_path(wrong).is_err(), "{wrong}");
        }
    }
}
