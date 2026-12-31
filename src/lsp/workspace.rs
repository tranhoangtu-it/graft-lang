//! What the editor holds, as projects: the files of each, what they parse to, and what
//! the checker says about them. A file is parsed again only when its text changed.

use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::ast::Node;
use crate::check::{self, Signatures};
use crate::diag::Diagnostic;
use crate::lexer::SyntaxError;
use crate::macros;
use crate::package::MANIFEST;
use crate::parser::{parse_among, Beside};
use crate::project::{self, module_of_path, Project, SourceFile};

use super::index::Index;
use super::recover::parse_around_errors;
use super::text::{key_of_path, uri_of_path, Lines};

/// A file the editor has open.
pub struct Doc {
    pub uri: String,
    /// Nothing for one that was never saved, such as `untitled:`.
    pub path: Option<PathBuf>,
    pub text: String,
    pub version: i64,
}

/// One file of a project. Its text is in `Proj::code`.
pub struct Unit {
    pub key: String,
    pub uri: String,
    pub errors: Vec<SyntaxError>,
    pub end_comments: Vec<String>,
    /// How many of the items are of this file.
    count: usize,
    /// When and how long it was on the disk, for a file that is not open.
    stamp: Option<(SystemTime, u64)>,
    changed: bool,
}

pub struct Proj {
    /// The folder with `main.gft`; nothing for a file by itself.
    pub root: Option<PathBuf>,
    pub units: Vec<Unit>,
    /// The files as they are in the editor, and the items of those that parse, together
    /// with what can be read of the others.
    pub code: Project,
    pub sigs: Signatures,
    /// What `graft check` says about these texts.
    pub diagnostics: Vec<Diagnostic>,
    pub index: OnceCell<Index>,
    /// What the files say to each other.
    pub beside: Beside,
    stale: bool,
}

impl Proj {
    fn new(root: Option<PathBuf>) -> Proj {
        Proj {
            root,
            units: Vec::new(),
            code: Project {
                files: Vec::new(),
                items: Vec::new(),
            },
            sigs: check::signatures(&[]),
            diagnostics: Vec::new(),
            index: OnceCell::new(),
            beside: Beside::default(),
            stale: true,
        }
    }

    pub fn file_of(&self, key: &str) -> Option<usize> {
        self.units.iter().position(|u| u.key == key)
    }

    pub fn text(&self, file: usize) -> &str {
        self.code.files.get(file).map_or("", |f| &f.text)
    }

    pub fn lines(&self, file: usize) -> Lines {
        Lines::new(self.text(file))
    }

    pub fn uri(&self, file: usize) -> &str {
        self.units.get(file).map_or("", |u| &u.uri)
    }

    /// Where the items of a file are in `code.items`.
    pub fn items_of(&self, file: usize) -> &[Node] {
        let start: usize = self.units.iter().take(file).map(|u| u.count).sum();
        let count = self.units.get(file).map_or(0, |u| u.count);
        self.code
            .items
            .get(start..start + count)
            .unwrap_or_default()
    }

    pub fn has_syntax_errors(&self) -> bool {
        self.units.iter().any(|u| !u.errors.is_empty())
    }

    pub fn index(&self) -> &Index {
        self.index.get_or_init(|| Index::of(self))
    }

    pub fn set_text(&mut self, file: usize, text: &str) {
        let (Some(source), Some(unit)) = (self.code.files.get_mut(file), self.units.get_mut(file))
        else {
            return;
        };
        if source.text != text {
            source.text = text.to_string();
            unit.changed = true;
            self.stale = true;
        }
    }

    /// The same project with other texts for some files, analyzed: to try out a change.
    pub fn copy(&self, texts: &BTreeMap<usize, String>) -> Proj {
        let mut copy = Proj::new(self.root.clone());
        for (k, (unit, file)) in self.units.iter().zip(&self.code.files).enumerate() {
            copy.units.push(Unit {
                key: unit.key.clone(),
                uri: unit.uri.clone(),
                errors: Vec::new(),
                end_comments: Vec::new(),
                count: 0,
                stamp: None,
                changed: true,
            });
            copy.code.files.push(SourceFile {
                path: file.path.clone(),
                text: texts.get(&k).unwrap_or(&file.text).clone(),
                module: file.module.clone(),
                shown: file.shown.clone(),
                written: None,
            });
        }
        copy.analyze();
        copy
    }

    /// Parses what changed and checks the whole again, if anything changed.
    pub fn analyze(&mut self) {
        if !self.stale {
            return;
        }
        // A macro of one file can be called in all others, so a change of it changes them.
        let texts = self.code.files.iter().map(|f| f.text.as_str());
        let with_macros: Vec<(usize, &str)> = match self.units.len() {
            1 => Vec::new(),
            _ => texts
                .enumerate()
                .filter(|(_, t)| macros::has_some(t))
                .collect(),
        };
        let mut start = 0;
        let beside = project::beside_of(&self.code.files);
        // What one file says can change how the others are read.
        let is_other = beside != self.beside;
        self.beside = beside;
        let mut calls = Vec::new();
        for (k, (unit, file)) in self.units.iter_mut().zip(&self.code.files).enumerate() {
            if unit.changed || is_other || !with_macros.is_empty() {
                let (module, beside) = (&file.module, &self.beside);
                let others = with_macros.iter().filter(|(of, _)| *of != k);
                let others: Vec<&str> = others.map(|(_, text)| *text).collect();
                let (items, end_comments, errors) =
                    match parse_among(&file.text, k as u32, module, beside, &others) {
                        Ok(p) => {
                            calls.push((k, p.written));
                            (p.items, p.end_comments, Vec::new())
                        }
                        Err(errors) => (
                            parse_around_errors(&file.text, k as u32, module, beside, &errors),
                            Vec::new(),
                            errors,
                        ),
                    };
                let new_count = items.len();
                let end = (start + unit.count).min(self.code.items.len());
                self.code.items.splice(start.min(end)..end, items);
                unit.count = new_count;
                unit.end_comments = end_comments;
                unit.errors = errors;
                unit.changed = false;
            }
            start += unit.count;
        }
        for (k, written) in calls {
            self.code.files[k].written = written;
        }
        // The check notes types and targets in the tree, which everything else reads.
        self.sigs = check::signatures_of(&self.code);
        let checked = check::check_with(&self.code, &self.sigs);
        self.diagnostics = match self.has_syntax_errors() {
            true => self
                .units
                .iter()
                .zip(&self.code.files)
                .flat_map(|(u, f)| project::syntax_diags(f, &u.errors))
                .collect(),
            false => checked,
        };
        self.index = OnceCell::new();
        self.stale = false;
    }
}

/// A file a project is made of: its path, the name it has for diagnostics, and its module.
struct Source {
    key: String,
    uri: String,
    path: Option<PathBuf>,
    name: String,
    module: String,
    /// The name it has in a package, empty for a file of the project itself.
    shown: String,
}

/// The outermost folder with a `main.gft` around `path`, but none above the folder the
/// editor has open around it.
fn project_root(path: &Path, open_folders: &[PathBuf]) -> Option<PathBuf> {
    let in_package = |a: &Path| a.join(MANIFEST).is_file() && path.starts_with(a.join("src"));
    if let Some(root) = path.ancestors().find(|a| in_package(a)) {
        return Some(root.to_path_buf());
    }
    const MOST_LEVELS: usize = 12;
    let key = key_of_path(path);
    let limit = open_folders
        .iter()
        .map(|f| key_of_path(f))
        .filter(|f| key.starts_with(&format!("{}/", f.trim_end_matches('/'))))
        .map(|f| f.trim_end_matches('/').len())
        .min();
    path.ancestors()
        .skip(1)
        .take(MOST_LEVELS)
        .take_while(|a| limit.is_none_or(|l| key_of_path(a).trim_end_matches('/').len() >= l))
        .filter(|a| !a.as_os_str().is_empty() && a.join("main.gft").is_file())
        .last()
        .map(Path::to_path_buf)
}

/// The path of a file from the root of its project, with `/`.
fn from_root(root: &Path, path: &Path) -> Option<String> {
    let (root_key, key) = (key_of_path(root), key_of_path(path));
    let rest = key.strip_prefix(root_key.trim_end_matches('/'))?;
    let count = rest.strip_prefix('/')?.split('/').count();
    let text = path.display().to_string().replace('\\', "/");
    let mut parts: Vec<&str> = text.rsplit('/').take(count).collect();
    parts.reverse();
    Some(parts.join("/"))
}

/// The order `graft check` reads the files of a folder in: the files of a folder, then
/// the folders in it.
fn order(relative: &str) -> Vec<(bool, String)> {
    let count = relative.split('/').count();
    let parts = relative.split('/').enumerate();
    parts.map(|(i, p)| (i + 1 < count, p.to_string())).collect()
}

fn single(doc: &Doc, key: &str) -> Source {
    Source {
        key: key.to_string(),
        uri: doc.uri.clone(),
        path: doc.path.clone(),
        name: doc
            .path
            .as_ref()
            .map_or_else(|| doc.uri.clone(), |p| p.display().to_string()),
        module: String::new(),
        shown: String::new(),
    }
}

/// The files of the project in `root`, with those the editor has that are not saved yet.
fn sources(root: &Path, docs: &HashMap<String, Doc>) -> Result<Vec<Source>, String> {
    if root.join(MANIFEST).is_file() {
        return with_packages(root, docs);
    }
    let mut found: HashMap<String, (String, PathBuf)> = HashMap::new();
    for path in project::source_paths(root)? {
        if let Some(relative) = from_root(root, &path) {
            found.insert(key_of_path(&path), (relative, path));
        }
    }
    for (key, doc) in docs {
        let Some(path) = &doc.path else { continue };
        let is_new = !found.contains_key(key) && !path.exists();
        if is_new && path.extension().is_some_and(|x| x == "gft") {
            if let Some(relative) = from_root(root, path) {
                found.insert(key.clone(), (relative, path.clone()));
            }
        }
    }
    let mut all: Vec<(String, (String, PathBuf))> = found.into_iter().collect();
    all.sort_by_cached_key(|(_, (relative, _))| order(relative));
    all.into_iter()
        .map(|(key, (relative, path))| {
            Ok(Source {
                uri: docs
                    .get(&key)
                    .map_or_else(|| uri_of_path(&path), |d| d.uri.clone()),
                module: module_of_path(&relative)?,
                name: path.display().to_string(),
                path: Some(path),
                key,
                shown: String::new(),
            })
        })
        .collect()
}

/// The same for a folder with a `graft.toml`, whose own files are in `src`.
fn with_packages(root: &Path, docs: &HashMap<String, Doc>) -> Result<Vec<Source>, String> {
    let source = |path: PathBuf, module: String, shown: String| {
        let key = key_of_path(&path);
        Source {
            uri: docs
                .get(&key)
                .map_or_else(|| uri_of_path(&path), |d| d.uri.clone()),
            name: path.display().to_string(),
            path: Some(path),
            key,
            module,
            shown,
        }
    };
    let mut all: Vec<Source> = project::listed(root)?
        .into_iter()
        .map(|(path, module, shown)| source(path, module, shown))
        .collect();
    let folder = root.join("src");
    let mut unsaved: Vec<(String, &PathBuf)> = docs
        .iter()
        .filter(|(key, _)| all.iter().all(|s| s.key != **key))
        .filter_map(|(_, doc)| doc.path.as_ref())
        .filter(|p| !p.exists() && p.extension().is_some_and(|x| x == "gft"))
        .filter_map(|p| Some((from_root(&folder, p)?, p)))
        .collect();
    unsaved.sort();
    for (relative, path) in unsaved {
        all.push(source(
            path.clone(),
            module_of_path(&relative)?,
            String::new(),
        ));
    }
    Ok(all)
}

#[derive(Default)]
pub struct Workspace {
    pub docs: HashMap<String, Doc>,
    pub projects: Vec<Proj>,
    /// The folders the editor has open.
    pub folders: Vec<PathBuf>,
}

impl Workspace {
    /// The project of a file and its number in it, analyzed.
    pub fn find(&mut self, key: &str) -> Option<(&Proj, usize)> {
        let at = self
            .projects
            .iter()
            .position(|p| p.file_of(key).is_some())?;
        let proj = self.projects.get_mut(at)?;
        proj.analyze();
        let file = proj.file_of(key)?;
        Some((proj, file))
    }

    /// Puts the text of an open file into its project.
    pub fn edited(&mut self, key: &str) {
        let Some(doc) = self.docs.get(key) else {
            return;
        };
        for proj in &mut self.projects {
            if let Some(file) = proj.file_of(key) {
                proj.set_text(file, &doc.text);
            }
        }
    }

    /// Finds out again which projects there are and what files they have: after a file was
    /// opened, closed or saved, or something changed on the disk.
    pub fn rescan(&mut self) {
        let mut wanted: Vec<(Option<PathBuf>, Vec<Source>)> = Vec::new();
        // A folder the editor has open is a project of its own if it has a `main.gft`,
        // so that its symbols are found before any file of it is open.
        let mut roots: Vec<PathBuf> = Vec::new();
        for folder in &self.folders {
            if folder.join("main.gft").is_file() || folder.join(MANIFEST).is_file() {
                roots.push(folder.clone());
            }
        }
        let mut keys: Vec<&String> = self.docs.keys().collect();
        keys.sort();
        let mut alone = Vec::new();
        for key in keys {
            let Some(doc) = self.docs.get(key) else {
                continue;
            };
            let root = doc
                .path
                .as_ref()
                .and_then(|p| project_root(p, &self.folders));
            match root {
                Some(root) if roots.iter().any(|r| key_of_path(r) == key_of_path(&root)) => {}
                Some(root) => roots.push(root),
                None => alone.push(key.clone()),
            }
        }
        for root in roots {
            match sources(&root, &self.docs) {
                Ok(found) => wanted.push((Some(root), found)),
                // A project that cannot be read, say for the name of one file: each open
                // file stands for itself.
                Err(_) => {
                    for (key, doc) in &self.docs {
                        if doc
                            .path
                            .as_ref()
                            .is_some_and(|p| from_root(&root, p).is_some())
                        {
                            alone.push(key.clone());
                        }
                    }
                }
            }
        }
        // What no project lists, such as a file in a hidden folder, stands for itself.
        for key in self.docs.keys() {
            let is_listed = wanted.iter().any(|(_, s)| s.iter().any(|s| s.key == *key));
            if !is_listed && !alone.contains(key) {
                alone.push(key.clone());
            }
        }
        alone.sort();
        alone.dedup();
        for key in &alone {
            if let Some(doc) = self.docs.get(key) {
                wanted.push((None, vec![single(doc, key)]));
            }
        }
        let mut before = std::mem::take(&mut self.projects);
        for (root, files) in wanted {
            let same = |p: &Proj| {
                p.root == root
                    && (root.is_some()
                        || p.units.first().map(|u| &u.key) == files.first().map(|f| &f.key))
            };
            let old = before.iter().position(same).map(|i| before.swap_remove(i));
            let proj = self.updated(old.unwrap_or_else(|| Proj::new(root)), files);
            self.projects.push(proj);
        }
    }

    /// The project with exactly these files, keeping what is parsed of those that are the
    /// same.
    fn updated(&self, mut proj: Proj, files: Vec<Source>) -> Proj {
        let same_list = proj.units.len() == files.len()
            && proj
                .units
                .iter()
                .zip(&proj.code.files)
                .zip(&files)
                .all(|((u, f), s)| u.key == s.key && f.module == s.module);
        let mut old: HashMap<String, (Unit, String)> = HashMap::new();
        let units = std::mem::take(&mut proj.units);
        let sources = std::mem::take(&mut proj.code.files);
        for (unit, source) in units.into_iter().zip(sources) {
            old.insert(unit.key.clone(), (unit, source.text));
        }
        // Items carry the number of their file, so another list means parsing all again.
        if !same_list {
            proj.code.items.clear();
            proj.stale = true;
        }
        for source in files {
            let before = old.remove(&source.key);
            let stamp = source.path.as_ref().and_then(|p| {
                let m = fs::metadata(p).ok()?;
                Some((m.modified().ok()?, m.len()))
            });
            let (text, stamp) = match (self.docs.get(&source.key), &before) {
                (Some(doc), _) => (doc.text.clone(), None),
                (None, Some((unit, text))) if unit.stamp.is_some() && unit.stamp == stamp => {
                    (text.clone(), stamp)
                }
                (None, _) => {
                    let read = source.path.as_ref().map(|p| project::read_text(p));
                    (read.and_then(Result::ok).unwrap_or_default(), stamp)
                }
            };
            let unit = match before {
                Some((mut unit, old_text)) => {
                    let differs = old_text != text;
                    unit.changed |= differs || !same_list;
                    proj.stale |= unit.changed;
                    if !same_list {
                        unit.count = 0;
                    }
                    Unit {
                        uri: source.uri,
                        stamp,
                        ..unit
                    }
                }
                None => Unit {
                    key: source.key,
                    uri: source.uri,
                    errors: Vec::new(),
                    end_comments: Vec::new(),
                    count: 0,
                    stamp,
                    changed: true,
                },
            };
            proj.units.push(unit);
            proj.code.files.push(SourceFile {
                path: source.name,
                text,
                module: source.module,
                shown: source.shown,
                written: None,
            });
        }
        proj
    }
}
