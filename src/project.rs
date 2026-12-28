//! A project is a file or a directory of `.gft` files. The files of one directory
//! share a namespace. A directory in it is a module: what its files declare is
//! called `json::parse` from outside.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::ast::Node;
use crate::defs::LIBRARY;
use crate::diag::{line_col, Diagnostic};
use crate::lexer::SyntaxError;
use crate::parser::{parse_in, ParsedFile};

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

/// Whether a directory can be a module: its name has to be one in the language.
fn is_module_name(name: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && name.chars().all(word)
}

/// Adds the source files in `folder` and below it, each with its module.
fn collect_folder(
    folder: &Path,
    module: &str,
    out: &mut Vec<(PathBuf, String)>,
) -> Result<(), String> {
    let failed = |e: io::Error| format!("cannot read `{}`: {e}", folder.display());
    let mut files = Vec::new();
    let mut folders = Vec::new();
    for entry in fs::read_dir(folder).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let path = entry.path();
        // A link to a folder is not followed: it could lead back to where we are.
        if entry.file_type().map_err(failed)?.is_dir() {
            folders.push((path, entry.file_name().to_string_lossy().into_owned()));
        } else if path.extension().is_some_and(|x| x == "gft") {
            files.push(path);
        }
    }
    files.sort();
    folders.sort();
    out.extend(files.into_iter().map(|p| (p, module.to_string())));
    for (path, name) in folders.into_iter().filter(|(_, n)| !n.starts_with('.')) {
        let inner = match module {
            "" => name.clone(),
            outer => format!("{outer}::{name}"),
        };
        let before = out.len();
        collect_folder(&path, &inner, out)?;
        if out.len() > before && (!is_module_name(&name) || inner == LIBRARY) {
            return Err(format!(
                "the folder `{}` holds .gft files, so it is a module, but `{name}` cannot be the name of one; use letters, digits and `_`, and not `{LIBRARY}`",
                path.display()
            ));
        }
    }
    Ok(())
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
    Ok(out)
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

/// Files as read plus the parse result of each (kept per file, in file order).
pub struct Loaded {
    pub files: Vec<SourceFile>,
    pub parsed: Vec<Result<ParsedFile, SyntaxError>>,
}

/// Reads a source file (a UTF-8 byte-order mark is dropped).
pub fn read_text(path: &Path) -> Result<String, String> {
    let raw =
        fs::read_to_string(path).map_err(|e| format!("cannot read `{}`: {e}", path.display()))?;
    Ok(raw.trim_start_matches('\u{feff}').to_string())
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
    let parsed = crate::par::par_map(&indexed, |&(i, f)| parse_in(&f.text, i as u32, &f.module));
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
            Err(e) => diags.push(syntax_diag(&file.path, &file.text, &e)),
        }
    }
    Ok((Project { files, items }, diags))
}
