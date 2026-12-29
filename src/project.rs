//! A project is a file, or a directory with a `main.gft`. Every other file beside
//! that is a module: what `json.gft` declares is called `json::parse` from outside.
//! So is a directory, all its files together.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::ast::Node;
use crate::defs::LIBRARY;
use crate::diag::{line_col, Diagnostic};
use crate::lexer::{is_name, SyntaxError};
use crate::parser::{parse_all, ParsedFile};

pub struct SourceFile {
    pub path: String,
    pub text: String,
    /// The module its items are in, empty at the root.
    pub module: String,
}

impl SourceFile {
    /// A file of the root module.
    pub fn new(path: impl Into<String>, text: impl Into<String>) -> SourceFile {
        SourceFile {
            path: path.into(),
            text: text.into(),
            module: String::new(),
        }
    }
}

pub struct Project {
    pub files: Vec<SourceFile>,
    /// All items of all files, in file order. `Node.span.file` indexes `files`.
    pub items: Vec<Node>,
}

/// The files' names as runtime errors show them: with `/`, and without the
/// directories they all share, so a build does not depend on where it is done.
pub fn file_names(files: &[SourceFile]) -> Vec<String> {
    let paths: Vec<String> = files.iter().map(|f| f.path.replace('\\', "/")).collect();
    let folder = |p: &str| p.rfind('/').map_or(0, |i| i + 1);
    let mut shared = paths.first().map_or("", |p| &p[..folder(p)]);
    for p in &paths {
        while !p.starts_with(shared) {
            shared = &shared[..folder(&shared[..shared.len() - 1])];
        }
    }
    let skip = shared.len();
    paths.iter().map(|p| p[skip..].to_string()).collect()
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
fn collect_folder(
    folder: &Path,
    from_root: &str,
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
        } else if path.extension().is_some_and(|x| x == "gft") {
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
        collect_folder(&path, &inner, out)?;
    }
    Ok(())
}

/// Where the files of a project are.
pub(crate) fn source_paths(path: &Path) -> Result<Vec<PathBuf>, String> {
    Ok(collect_paths(path)?.into_iter().map(|(p, _)| p).collect())
}

fn collect_paths(path: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    if path.is_file() {
        return Ok(vec![(path.to_path_buf(), String::new())]);
    }
    if !path.is_dir() {
        return Err(format!("`{}` is not a file or directory", path.display()));
    }
    let mut out = Vec::new();
    collect_folder(path, "", &mut out)?;
    if out.is_empty() {
        return Err(format!("no .gft files in `{}`", path.display()));
    }
    out.into_iter()
        .map(|(path, from_root)| Ok((path, module_of_path(&from_root)?)))
        .collect()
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
    let diag = |e| syntax_diag(&file.path, &file.text, e);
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
    let paths = collect_paths(path)?;
    let mut files = Vec::with_capacity(paths.len());
    for (p, module) in paths {
        files.push(SourceFile {
            text: read_text(&p)?,
            path: p.display().to_string(),
            module,
        });
    }
    let indexed: Vec<(usize, &SourceFile)> = files.iter().enumerate().collect();
    let parsed = crate::par::par_map(&indexed, |&(i, f)| parse_all(&f.text, i as u32, &f.module));
    Ok(Loaded { files, parsed })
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
