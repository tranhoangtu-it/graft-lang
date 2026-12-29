//! Projects with a `graft.toml`: their sources are in `src/`, and the packages they
//! depend on are part of the program, each under its name.

pub mod cli;
mod fetch;
pub mod manifest;
mod resolve;
mod sha256;
mod toml;

use std::path::{Path, PathBuf};

pub use manifest::MANIFEST;
pub use resolve::Mode;

/// A package a project is built from.
pub struct Package {
    pub name: String,
    /// The folder with its `graft.toml`.
    pub folder: PathBuf,
}

/// A path as it is shown and handed to other programs: without the `\\?\` in front of
/// the full paths of Windows.
pub(crate) fn plain(path: &Path) -> String {
    let text = path.display().to_string();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => rest.to_string(),
        _ => text,
    }
}

/// The project that `path` stands for: a folder with a `graft.toml`, or its `src` folder
/// or a file in there. `None` for a file or a folder that is a program of its own.
pub fn root_of(path: &Path) -> Option<PathBuf> {
    if path.join(MANIFEST).is_file() {
        return Some(path.to_path_buf());
    }
    let is_source = path.is_dir() || path.is_file() && path.extension().is_some_and(|x| x == "gft");
    if !is_source {
        return None;
    }
    let above_src = |path: &Path| {
        let src = path
            .ancestors()
            .find(|a| a.file_name().is_some_and(|n| n == "src"))?;
        let root = src.parent()?;
        root.join(MANIFEST).is_file().then(|| root.to_path_buf())
    };
    // The way that was given comes first, so that messages say it too. From inside of
    // `src` only the full one has the name.
    above_src(path).or_else(|| above_src(&std::path::absolute(path).ok()?))
}

/// The folder with a `graft.toml` that the current one is in, as a path from here.
pub fn find_above() -> Option<String> {
    let here = std::env::current_dir().ok()?;
    let found = here.ancestors().position(|a| a.join(MANIFEST).is_file())?;
    Some(match found {
        0 => ".".to_string(),
        n => vec![".."; n].join("/"),
    })
}

/// Where `graft build` puts the program of a project: at its root, with its name.
pub fn output_of(path: &Path) -> Option<PathBuf> {
    let root = root_of(path)?;
    let manifest = manifest::read(&root).ok()?;
    Some(root.join(manifest.name))
}

/// The packages the project in `root` depends on, directly or through others, by name.
pub fn dependencies(root: &Path, mode: Mode) -> Result<Vec<Package>, String> {
    resolve::resolve(root, mode)
}
