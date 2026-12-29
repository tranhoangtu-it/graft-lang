//! Repositories are fetched by the `git` of the user into a cache, and checked out by
//! commit. Nothing of a package runs on the way: no hooks, filters or submodules.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::manifest::{Want, MANIFEST};
use super::resolve::hash_folder;
use super::sha256;

/// Where `graft` keeps what it fetched.
pub(super) fn home() -> Result<PathBuf, String> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let found = var("GRAFT_HOME").map(PathBuf::from).or_else(|| {
        if cfg!(windows) {
            var("LOCALAPPDATA").map(|d| PathBuf::from(d).join("graft"))
        } else {
            var("HOME").map(|d| PathBuf::from(d).join(".cache").join("graft"))
        }
    });
    let found = found.ok_or("set GRAFT_HOME to a folder for fetched packages")?;
    std::path::absolute(&found).map_err(|e| format!("GRAFT_HOME `{}`: {e}", found.display()))
}

/// Where a URL points: somewhere else, or to a folder here.
pub(super) enum Url {
    Remote,
    Local(PathBuf),
}

/// Only `https`, `ssh` and folders are fetched from. What starts with `-` would be an
/// option of `git` or of `ssh`, and `ext::..` runs a command.
pub(super) fn url_kind(url: &str) -> Result<Url, String> {
    let refused = |why: &str| {
        Err(format!(
            "`{url}` is not fetched: {why}; use `https://`, `ssh://`, `user@host:path` or a folder"
        ))
    };
    if url.is_empty() || url.starts_with('-') || url.chars().any(char::is_control) {
        return refused("it is empty, starts with `-` or has control characters");
    }
    if url.contains("::") {
        return refused("`::` would start a helper program");
    }
    if let Some((scheme, rest)) = url.split_once("://") {
        let host = rest.rsplit_once('@').map_or(rest, |(_, h)| h);
        return match scheme {
            "https" | "ssh" if rest.starts_with('-') || host.starts_with('-') => {
                refused("the host starts with `-`")
            }
            "https" | "ssh" => Ok(Url::Remote),
            "file" => Ok(Url::Local(PathBuf::from(rest))),
            _ => refused("this protocol is not allowed"),
        };
    }
    // `user@host:path` of ssh; a drive of Windows has one letter before its `:`.
    let colon = url.find(':');
    let is_scp = colon.is_some_and(|at| at > 1 && !url[..at].contains(['/', '\\']));
    if !is_scp {
        return Ok(Url::Local(PathBuf::from(url)));
    }
    let host = url.rsplit_once('@').map_or(url, |(_, h)| h);
    match host.starts_with('-') {
        true => refused("the host starts with `-`"),
        false => Ok(Url::Remote),
    }
}

/// Runs `git` with these arguments, each as it is, and gives what it printed.
fn git(args: &[&str]) -> Result<String, String> {
    const SETTINGS: [&str; 9] = [
        // The files are the same on every system, so their hash is.
        "core.autocrlf=false",
        "core.eol=lf",
        // A link could lead out of the package.
        "core.symlinks=false",
        "core.longpaths=true",
        "core.hooksPath=graft-has-no-hooks",
        "filter.lfs.smudge=",
        "filter.lfs.process=",
        "filter.lfs.required=false",
        "advice.detachedHead=false",
    ];
    let mut command = Command::new("git");
    for setting in SETTINGS {
        command.args(["-c", setting]);
    }
    // Set when `graft` runs inside of a hook, and would point to another repository.
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_COMMON_DIR",
        "GIT_NAMESPACE",
    ] {
        command.env_remove(name);
    }
    command
        .args(args)
        .env("GIT_ALLOW_PROTOCOL", "https:ssh:file")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null());
    let out = command
        .output()
        .map_err(|e| format!("cannot run `git`: {e}; a git dependency needs `git` on the PATH"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(format!("`git` failed: {}", said.trim()))
}

/// The folder of one commit of one repository.
pub(super) fn checkout_folder(home: &Path, url: &str, commit: &str) -> PathBuf {
    let of_url = &sha256::hex(url.as_bytes())[..16];
    home.join("git").join(of_url).join(commit)
}

/// A folder that goes away unless it was moved.
struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        // Best effort: it is in the cache, and a later fetch makes its own.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Fetches `url`, checks out what is wanted, and gives the commit and its folder.
pub(super) fn fetch(home: &Path, url: &str, want: &Want) -> Result<(String, PathBuf), String> {
    let base = home.join("tmp");
    fs::create_dir_all(&base).map_err(|e| format!("cannot make `{}`: {e}", base.display()))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let temporary = Temporary(base.join(format!("{}-{now:x}", std::process::id())));
    let folder = super::plain(&temporary.0);
    git(&["clone", "--quiet", "--no-checkout", "--", url, &folder])
        .map_err(|e| format!("cannot fetch `{url}`: {e}"))?;
    let reference = match want {
        Want::Newest => "HEAD".to_string(),
        Want::Tag(t) => format!("refs/tags/{t}"),
        Want::Branch(b) => format!("refs/remotes/origin/{b}"),
        Want::Rev(r) => r.clone(),
    };
    let of_commit = format!("{reference}^{{commit}}");
    let commit = git(&[
        "-C",
        &folder,
        "rev-parse",
        "--verify",
        "--quiet",
        &of_commit,
    ])
    .map_err(|_| match want.key() {
        Some((kind, name)) => format!("`{url}` has no {kind} `{name}`"),
        None => format!("`{url}` has no commit"),
    })?;
    let target = checkout_folder(home, url, &commit);
    git(&["-C", &folder, "checkout", "--quiet", "--detach", &commit])
        .map_err(|e| format!("cannot check out `{commit}` of `{url}`: {e}"))?;
    if target.join(MANIFEST).is_file() {
        // What was fetched before must not be locked if it has been changed since.
        if hash_folder(&target)? != hash_folder(&temporary.0)? {
            return Err(format!(
                "the content of `{}` is not that of the commit; delete that folder",
                super::plain(&target)
            ));
        }
    } else {
        let parent = target.parent().unwrap_or(home);
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot make `{}`: {e}", parent.display()))?;
        // Another build may have been quicker, which is as good.
        if let Err(e) = fs::rename(&temporary.0, &target) {
            if !target.join(MANIFEST).is_file() {
                return Err(match temporary.0.join(MANIFEST).is_file() {
                    true => format!("cannot write `{}`: {e}", target.display()),
                    false => format!("`{url}` is no Graft package: it has no `{MANIFEST}`"),
                });
            }
        }
    }
    Ok((commit, target))
}
