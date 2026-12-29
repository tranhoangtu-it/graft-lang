//! From `graft.toml` to the folders of every package a project is built from, each one
//! once. What comes from a repository is held to the commit and the content that
//! `graft.lock` names.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::fetch::{self, url_kind, Url};
use super::manifest::{self, Dependency, Locked, Manifest, Source, LOCK, MANIFEST};
use super::{plain, sha256, Package};
use crate::project::collect_folder;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// Take what is locked, and lock what is not yet.
    Build,
    /// Look again for every commit.
    Update,
    /// Take only what is here: nothing is fetched and nothing written.
    Offline,
}

/// The files of a package that a build takes, `graft.toml` first, with their names
/// from its folder.
fn contents(folder: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    let mut files = vec![(folder.join(MANIFEST), MANIFEST.to_string())];
    let src = folder.join("src");
    if src.is_dir() {
        collect_folder(&src, "src/", &mut files)?;
    }
    Ok(files)
}

/// The hash of what a build takes from the package in `folder`.
fn hash_of(files: &[(PathBuf, String)]) -> Result<String, String> {
    let mut all = Vec::new();
    for (path, name) in files {
        let bytes = fs::read(path).map_err(|e| format!("cannot read `{}`: {e}", plain(path)))?;
        all.extend_from_slice(name.as_bytes());
        all.push(0);
        all.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        all.extend_from_slice(&bytes);
    }
    Ok(sha256::hex(&all))
}

pub(super) fn hash_folder(folder: &Path) -> Result<String, String> {
    hash_of(&contents(folder)?)
}

/// Length and time of every file, which change when one is written.
fn stamp_of(hash: &str, files: &[(PathBuf, String)]) -> String {
    let mut out = format!("{hash}\n");
    for (path, name) in files {
        let about = fs::metadata(path).ok();
        let time = about
            .as_ref()
            .and_then(|a| a.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        let len = about.map_or(0, |a| a.len());
        out.push_str(&format!("{len} {time} {name}\n"));
    }
    out
}

/// Refuses a folder of the cache whose content is not the locked one. It is read once
/// and then only looked at, until a file in it or the lock changes.
fn verify(folder: &Path, hash: &str) -> Result<(), String> {
    let files = contents(folder)?;
    let note = folder.with_extension("ok");
    let stamp = stamp_of(hash, &files);
    if fs::read_to_string(&note).is_ok_and(|known| known == stamp) {
        return Ok(());
    }
    if hash_of(&files)? != hash {
        return Err(format!(
            "the content of `{}` is not what `{LOCK}` has the hash of; delete that folder to fetch it again, or run `graft update` if the lock is wrong",
            plain(folder)
        ));
    }
    // Only saves the work next time, so a cache that cannot be written is no error.
    let _ = fs::write(&note, stamp);
    Ok(())
}

/// One package that is taken, and what tells it from another one of its name.
struct Found {
    identity: String,
    /// How it was asked for, for a message.
    asked: String,
    package: Package,
}

struct Resolver {
    mode: Mode,
    root: String,
    home: Option<PathBuf>,
    locked: Vec<Locked>,
    used: Vec<Locked>,
    found: BTreeMap<String, Found>,
    /// The packages from the project to the one whose dependencies are looked at.
    chain: Vec<String>,
}

/// Where the manifest that is being looked at is, and the checkout it is part of if it
/// came from a repository.
struct From<'a> {
    folder: &'a Path,
    checkout: Option<&'a Path>,
}

impl Resolver {
    fn home(&mut self) -> Result<PathBuf, String> {
        match &self.home {
            Some(h) => Ok(h.clone()),
            None => Ok(self.home.insert(fetch::home()?).clone()),
        }
    }

    fn visit(&mut self, manifest: &Manifest, from: &From<'_>) -> Result<(), String> {
        for dependency in &manifest.dependencies {
            self.take(dependency, from).map_err(|why| {
                let file = plain(&from.folder.join(MANIFEST));
                // The innermost place says it; those around it would repeat it.
                match why.contains(MANIFEST) {
                    true => why,
                    false => format!("{file}:{}: {why}", dependency.line),
                }
            })?;
        }
        Ok(())
    }

    fn take(&mut self, dependency: &Dependency, from: &From<'_>) -> Result<(), String> {
        let name = &dependency.name;
        let chain = || {
            let mut all = vec![self.root.clone()];
            all.extend(self.chain.iter().cloned());
            all.push(name.clone());
            all.join(" -> ")
        };
        if *name == self.root || self.chain.contains(name) {
            return Err(format!("the dependencies go in a circle: {}", chain()));
        }
        let (folder, checkout, identity) = match &dependency.source {
            Source::Path(path) => self.local(name, path, from)?,
            Source::Git { .. } => self.repository(dependency, from)?,
        };
        let asked = format!(
            "`{}` in {}",
            dependency.source.written(),
            plain(&from.folder.join(MANIFEST))
        );
        if let Some(other) = self.found.get(name) {
            return match other.identity == identity {
                true => Ok(()),
                false => Err(format!(
                    "two packages are called `{name}`, and a program can have one: {} and {asked}. Make both mean the same commit or folder",
                    other.asked
                )),
            };
        }
        let manifest = manifest::read(&folder)?;
        if manifest.name != *name {
            return Err(format!(
                "the package in `{}` is called `{}`, so it is that name the dependency has, not `{name}`",
                plain(&folder),
                manifest.name
            ));
        }
        let package = Package {
            name: name.clone(),
            folder: folder.clone(),
        };
        self.found.insert(
            name.clone(),
            Found {
                identity,
                asked,
                package,
            },
        );
        self.chain.push(name.clone());
        let inner = From {
            folder: &folder,
            checkout: checkout.as_deref(),
        };
        self.visit(&manifest, &inner)?;
        self.chain.pop();
        Ok(())
    }

    /// The folder of a `path` dependency, the checkout it is in, and what it is.
    fn local(
        &mut self,
        name: &str,
        path: &str,
        from: &From<'_>,
    ) -> Result<(PathBuf, Option<PathBuf>, String), String> {
        let folder = from.folder.join(path);
        let real = fs::canonicalize(&folder).map_err(|e| {
            format!(
                "dependency `{name}`: there is no folder `{}` ({e})",
                plain(&folder)
            )
        })?;
        if from.checkout.is_some_and(|c| !real.starts_with(c)) {
            return Err(format!(
                "dependency `{name}`: a package of a repository can only take folders of that repository, not `{path}`"
            ));
        }
        let identity = plain(&real);
        Ok((folder, from.checkout.map(Path::to_path_buf), identity))
    }

    /// The same for a `git` dependency, which is fetched unless it is here already.
    fn repository(
        &mut self,
        dependency: &Dependency,
        from: &From<'_>,
    ) -> Result<(PathBuf, Option<PathBuf>, String), String> {
        let Source::Git { url, want } = &dependency.source else {
            return Err("not a repository".to_string());
        };
        let name = &dependency.name;
        let source = match want.key() {
            None => format!("git+{url}"),
            Some((key, value)) => format!("git+{url}?{key}={value}"),
        };
        let address = match url_kind(url)? {
            Url::Remote => url.clone(),
            Url::Local(_) if from.checkout.is_some() => {
                return Err(format!(
                    "dependency `{name}`: a package of a repository cannot take a repository from a folder of this machine, `{url}`"
                ));
            }
            Url::Local(_) if url.starts_with("file://") => url.clone(),
            Url::Local(path) => {
                let there = fs::canonicalize(from.folder.join(&path)).map_err(|e| {
                    format!("dependency `{name}`: there is no repository at `{url}` ({e})")
                })?;
                plain(&there)
            }
        };
        let home = self.home()?;
        let is_this = |l: &&Locked| l.name == *name && l.source == source;
        let known = self.used.iter().find(is_this).cloned().or_else(|| {
            let locked = self.locked.iter().find(is_this).cloned();
            locked.filter(|_| self.mode != Mode::Update)
        });
        let (locked, folder) = match known {
            Some(locked) => {
                let folder = fetch::checkout_folder(&home, &address, &locked.commit);
                if !folder.join(MANIFEST).is_file() {
                    if self.mode == Mode::Offline {
                        return Err(format!("`{name}` is not fetched yet"));
                    }
                    let wanted = manifest::Want::Rev(locked.commit.clone());
                    fetch::fetch(&home, &address, &wanted)?;
                }
                verify(&folder, &locked.hash)?;
                (locked, folder)
            }
            None => {
                if self.mode == Mode::Offline {
                    return Err(format!("`{name}` is not locked yet"));
                }
                let (commit, folder) = fetch::fetch(&home, &address, want)?;
                let hash = hash_folder(&folder)?;
                let locked = Locked {
                    name: name.clone(),
                    source,
                    commit,
                    hash,
                };
                (locked, folder)
            }
        };
        let identity = format!("commit {}", locked.commit);
        if !self.used.contains(&locked) {
            self.used.push(locked);
        }
        let real = fs::canonicalize(&folder)
            .map_err(|e| format!("cannot read `{}`: {e}", plain(&folder)))?;
        Ok((folder, Some(real), identity))
    }
}

fn read_lock(path: &Path) -> Result<Vec<Locked>, String> {
    let shown = plain(path);
    match fs::read_to_string(path) {
        Ok(text) => manifest::parse_lock(&text)
            .map_err(|(line, what)| format!("{shown}:{line}: {what}; delete it to write it anew")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("cannot read `{shown}`: {e}")),
    }
}

/// The packages of the project in `root`, by name, and `graft.lock` brought up to date.
pub(super) fn resolve(root: &Path, mode: Mode) -> Result<Vec<Package>, String> {
    let manifest = manifest::read(root)?;
    if manifest.dependencies.is_empty() && !root.join(LOCK).exists() {
        return Ok(Vec::new());
    }
    let lock = root.join(LOCK);
    let locked = read_lock(&lock)?;
    let mut resolver = Resolver {
        mode,
        root: manifest.name.clone(),
        home: None,
        locked: locked.clone(),
        used: Vec::new(),
        found: BTreeMap::new(),
        chain: Vec::new(),
    };
    let from = From {
        folder: if root.as_os_str().is_empty() {
            Path::new(".")
        } else {
            root
        },
        checkout: None,
    };
    resolver.visit(&manifest, &from)?;
    let mut used = resolver.used;
    used.sort_by(|a, b| (&a.name, &a.source).cmp(&(&b.name, &b.source)));
    if mode != Mode::Offline && used != locked {
        let written = match used.is_empty() {
            true => fs::remove_file(&lock),
            false => fs::write(&lock, manifest::print_lock(&used)),
        };
        written.map_err(|e| format!("cannot write `{}`: {e}", plain(&lock)))?;
    }
    Ok(resolver.found.into_values().map(|f| f.package).collect())
}
