//! A project is a file or a directory of `.gft` files sharing one namespace.

use std::fs;
use std::path::{Path, PathBuf};

use crate::ast::Node;
use crate::diag::{line_col, Diagnostic};
use crate::lexer::SyntaxError;
use crate::parser::{parse_file, ParsedFile};

pub struct SourceFile {
    pub path: String,
    pub text: String,
}

pub struct Project {
    pub files: Vec<SourceFile>,
    /// All functions of all files, in file order. `Node.span.file` indexes `files`.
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

fn collect_paths(path: &Path) -> Result<Vec<PathBuf>, String> {
    if path.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    if !path.is_dir() {
        return Err(format!("`{}` is not a file or directory", path.display()));
    }
    let entries =
        fs::read_dir(path).map_err(|e| format!("cannot read `{}`: {e}", path.display()))?;
    let mut out: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "gft"))
        .collect();
    out.sort();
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
    for p in &paths {
        files.push(SourceFile {
            path: p.display().to_string(),
            text: read_text(p)?,
        });
    }
    let indexed: Vec<(usize, &SourceFile)> = files.iter().enumerate().collect();
    let parsed = crate::par::par_map(&indexed, |&(i, f)| parse_file(&f.text, i as u32));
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
