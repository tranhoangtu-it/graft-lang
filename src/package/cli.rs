//! `graft new`, `init`, `add`, `remove` and `update`.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use super::fetch::{self, url_kind, Url};
use super::manifest::{self, name_problem, want_problem, Source, Want, LOCK, MANIFEST};
use super::{dependencies, find_above, plain, Mode};

const USAGE: [(&str, &str); 5] = [
    ("new", "graft new [--lib] <name>"),
    ("init", "graft init [--lib] [name]"),
    (
        "add",
        "graft add <path-or-git-url> [--tag t | --branch b | --rev commit]",
    ),
    ("remove", "graft remove <name>"),
    ("update", "graft update"),
];

struct Asked {
    lib: bool,
    want: Option<Want>,
    name: Option<String>,
}

fn read(args: &[String], command: &str) -> Result<Asked, String> {
    let usage = USAGE
        .iter()
        .find(|(c, _)| *c == command)
        .map_or("", |u| u.1);
    let wrong = || format!("usage: {usage}");
    let mut asked = Asked {
        lib: false,
        want: None,
        name: None,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let (flag, given) = match arg.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_string())),
            _ => (arg.as_str(), None),
        };
        match flag {
            "--lib" if matches!(command, "new" | "init") => asked.lib = true,
            "--tag" | "--branch" | "--rev" if command == "add" && asked.want.is_none() => {
                let value = given.or_else(|| args.next().cloned()).ok_or_else(wrong)?;
                let want = match flag {
                    "--tag" => Want::Tag(value),
                    "--branch" => Want::Branch(value),
                    _ => Want::Rev(value),
                };
                if let Some(problem) = want_problem(&want) {
                    return Err(problem);
                }
                asked.want = Some(want);
            }
            _ if arg.starts_with('-') => return Err(wrong()),
            _ if command != "update" && asked.name.is_none() => asked.name = Some(arg.clone()),
            _ => return Err(wrong()),
        }
    }
    if matches!(command, "new" | "add" | "remove") && asked.name.is_none() {
        return Err(wrong());
    }
    Ok(asked)
}

/// Runs one of the commands.
pub fn run(command: &str, args: &[String]) -> Result<(), String> {
    let asked = read(args, command)?;
    let name = asked.name.unwrap_or_default();
    match command {
        "new" => new(&name, asked.lib),
        "init" => init(Path::new("."), &name, asked.lib),
        _ => {
            let root = find_above().ok_or_else(|| {
                format!("there is no `{MANIFEST}` here or above; `graft init` writes one")
            })?;
            let root = PathBuf::from(if root == "." { String::new() } else { root });
            match command {
                "add" => add(&root, &name, asked.want),
                "remove" => remove(&root, &name),
                _ => dependencies(&root, Mode::Update).map(drop),
            }
        }
    }
}

fn manifest_text(name: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n\n[dependencies]\n")
}

const PROGRAM: &str = "\
fn greeting() -> string { \"Hello, world!\" }

fn main() { print(greeting()); }

fn test_greeting() { assert_eq(greeting(), \"Hello, world!\"); }
";

const LIBRARY_PROGRAM: &str = "\
// Who depends on this package calls it `NAME::greeting`. A name that starts with `_` is
// for this package alone.
fn greeting(name: &string) -> string { \"Hello, {name}!\" }

fn test_greeting() { assert_eq(greeting(\"you\"), \"Hello, you!\"); }
";

fn agents(name: &str, lib: bool) -> String {
    let what = match lib {
        true => "a library in Graft; `src/lib.gft` and the files beside it are what others use",
        false => "a program in Graft; it starts in `src/main.gft`",
    };
    let run = match lib {
        true => "",
        false => "- `graft run` builds and runs the program.\n",
    };
    format!(
        "# {name}\n\nThis is {what}.\n\n\
         - `graft guide` prints the language on one page. Read it before writing Graft.\n\
         - `graft check --fix` finds errors and writes the fixes it is sure of.\n\
         - `graft test` runs every function called `test_..`.\n\
         {run}\
         - `graft add <path-or-git-url>` adds a dependency; `graft.toml` lists them.\n\n\
         Each command works from any folder of the project.\n"
    )
}

/// Writes a file unless there is one already.
fn put(path: &Path, text: &str) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    fs::write(path, text).map_err(|e| format!("cannot write `{}`: {e}", plain(path)))
}

/// The name of the package in a folder: `my-tool` holds `my_tool`.
fn name_of(folder: &Path) -> String {
    let own = folder.file_name().and_then(|n| n.to_str());
    own.unwrap_or_default().replace('-', "_")
}

/// Makes the folder `path`, whose last part is the name of the project.
fn new(path: &str, lib: bool) -> Result<(), String> {
    let folder = Path::new(path);
    let name = name_of(folder);
    if let Some(problem) = name_problem(&name) {
        return Err(problem);
    }
    match fs::create_dir(folder) {
        Ok(()) => init(folder, &name, lib),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(format!(
            "`{path}` is there already; `graft init` in it makes a project of it"
        )),
        Err(e) => Err(format!("cannot make the folder `{path}`: {e}")),
    }
}

fn init(folder: &Path, name: &str, lib: bool) -> Result<(), String> {
    if folder.join(MANIFEST).exists() {
        return Err(format!("there is a `{MANIFEST}` here already"));
    }
    let name = match name {
        "" => {
            let full = std::path::absolute(folder).map_err(|e| e.to_string())?;
            name_of(&full)
        }
        name => name.to_string(),
    };
    if let Some(problem) = name_problem(&name) {
        return Err(format!("{problem}; `graft init <name>` gives another one"));
    }
    let src = folder.join("src");
    let is_source = |p: PathBuf| p.extension().is_some_and(|x| x == "gft");
    let outside = fs::read_dir(folder).is_ok_and(|all| all.flatten().any(|e| is_source(e.path())));
    if outside && !src.is_dir() {
        return Err(
            "the sources of a project are in `src/`: move the `.gft` files there, then run this again"
                .to_string(),
        );
    }
    fs::create_dir_all(&src).map_err(|e| format!("cannot make `{}`: {e}", plain(&src)))?;
    let (file, text) = match lib {
        true => ("lib.gft", LIBRARY_PROGRAM.replace("NAME", &name)),
        false => ("main.gft", PROGRAM.to_string()),
    };
    // Sources that are there stay as they are.
    let has_sources = fs::read_dir(&src).is_ok_and(|mut all| all.next().is_some());
    if !has_sources {
        put(&src.join(file), &text)?;
    }
    let built = match lib {
        true => "*.exe\n".to_string(),
        false => format!("*.exe\n/{name}\n"),
    };
    put(&folder.join(".gitignore"), &built)?;
    put(&folder.join("AGENTS.md"), &agents(&name, lib))?;
    put(&folder.join(MANIFEST), &manifest_text(&name))
}

/// The way from `from` to `to`, both full paths, with `/`.
fn relative(from: &Path, to: &Path) -> String {
    let parts = |p: &Path| {
        p.components()
            .map(|c| c.as_os_str().to_owned())
            .collect::<Vec<_>>()
    };
    let (a, b) = (parts(from), parts(to));
    let shared = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    // Nothing in common, as on two drives of Windows: only the full path leads there.
    let roots = |p: &Path| {
        p.components()
            .take_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
            .count()
    };
    if shared < roots(to).max(1) {
        return plain(to).replace('\\', "/");
    }
    let mut way: Vec<String> = vec!["..".to_string(); a.len() - shared];
    way.extend(b[shared..].iter().map(|c| c.to_string_lossy().into_owned()));
    match way.is_empty() {
        true => ".".to_string(),
        false => way.join("/"),
    }
}

/// A folder given on the command line, as `graft.toml` in `root` says it.
fn from_root(root: &Path, given: &str) -> Result<String, String> {
    let full = |p: &Path| {
        fs::canonicalize(p).map_err(|e| format!("there is no folder `{}` ({e})", p.display()))
    };
    let target = full(Path::new(given))?;
    if Path::new(given).is_absolute() {
        return Ok(given.replace('\\', "/"));
    }
    let root = if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    };
    Ok(relative(&full(root)?, &target))
}

/// The dependency that `spec` means, and the name of the package there.
fn found(root: &Path, spec: &str, want: Option<Want>) -> Result<(String, Source), String> {
    let kind = url_kind(spec)?;
    let folder = Path::new(spec);
    // A folder with a manifest is used as it is, unless a commit of it is asked for.
    let is_folder = matches!(&kind, Url::Local(_)) && !spec.starts_with("file://");
    if is_folder && want.is_none() && folder.join(MANIFEST).is_file() {
        let name = manifest::read(folder)?.name;
        return Ok((name, Source::Path(from_root(root, spec)?)));
    }
    if is_folder && !folder.is_dir() {
        return Err(format!("there is no folder `{spec}`"));
    }
    if is_folder
        && want.is_none()
        && !folder.join(".git").exists()
        && !folder.join("HEAD").is_file()
    {
        return Err(format!(
            "`{spec}` is no Graft package: it has no `{MANIFEST}`"
        ));
    }
    let want = want.unwrap_or(Want::Newest);
    let (address, written) = match is_folder {
        false => (spec.to_string(), spec.to_string()),
        true => {
            let there = fs::canonicalize(folder)
                .map_err(|e| format!("there is no repository at `{spec}` ({e})"))?;
            (plain(&there), from_root(root, spec)?)
        }
    };
    // Written so, it is read as a folder again.
    let written = match is_folder && !written.starts_with('.') && !folder.is_absolute() {
        true => format!("./{written}"),
        false => written,
    };
    let (_, checkout) = fetch::fetch(&fetch::home()?, &address, &want)?;
    let name = manifest::read(&checkout)?.name;
    Ok((name, Source::Git { url: written, want }))
}

/// The text of `graft.toml` with the line of dependency `name` replaced by `new`,
/// taken out, or `new` added to `[dependencies]`.
fn edited(text: &str, name: &str, new: Option<&str>) -> Result<String, String> {
    let manifest =
        manifest::parse(text).map_err(|(line, what)| format!("{MANIFEST}:{line}: {what}"))?;
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    match manifest.dependencies.iter().find(|d| d.name == name) {
        Some(old) => match new {
            Some(new) => lines[old.line - 1] = new.to_string(),
            None => drop(lines.remove(old.line - 1)),
        },
        None => {
            let Some(new) = new else {
                return Err(format!("`{name}` is no dependency of this project"));
            };
            let is_header = |l: &String| {
                l.split('#').next().unwrap_or_default().replace(' ', "") == "[dependencies]"
            };
            let after = match manifest.dependencies.iter().map(|d| d.line).max() {
                Some(last) => last,
                None => match lines.iter().position(is_header) {
                    Some(header) => header + 1,
                    None => {
                        lines.extend(["".to_string(), "[dependencies]".to_string()]);
                        lines.len()
                    }
                },
            };
            lines.insert(after, new.to_string());
        }
    }
    Ok(lines.join(end) + end)
}

/// Writes the new `graft.toml` and locks what it says. If that fails, both files stay
/// as they were.
fn change(root: &Path, name: &str, new: Option<&str>) -> Result<(), String> {
    let path = root.join(MANIFEST);
    let shown = plain(&path);
    let old = fs::read_to_string(&path).map_err(|e| format!("cannot read `{shown}`: {e}"))?;
    let lock = fs::read(root.join(LOCK)).ok();
    let text = edited(&old, name, new)?;
    fs::write(&path, text).map_err(|e| format!("cannot write `{shown}`: {e}"))?;
    if let Err(why) = dependencies(root, Mode::Build) {
        // Best effort: what is wrong has been told already.
        let _ = fs::write(&path, old);
        if let Some(lock) = lock {
            let _ = fs::write(root.join(LOCK), lock);
        }
        return Err(why);
    }
    Ok(())
}

fn add(root: &Path, spec: &str, want: Option<Want>) -> Result<(), String> {
    let (name, source) = found(root, spec, want)?;
    if let Some(problem) = name_problem(&name) {
        return Err(problem);
    }
    change(root, &name, Some(&format!("{name} = {}", source.written())))
}

fn remove(root: &Path, name: &str) -> Result<(), String> {
    change(root, name, None)
}

#[cfg(test)]
mod tests {
    use super::{edited, relative};
    use std::path::Path;

    #[test]
    fn lines_of_dependencies_are_added_replaced_and_removed() {
        let head = "[package]\nname = \"a\"\nversion = \"1\"\n";
        let b = "b = { path = \"b\" }";
        let c = "c = { path = \"c\" }";
        let one = edited(head, "b", Some(b)).expect("added");
        assert_eq!(one, format!("{head}\n[dependencies]\n{b}\n"));
        let two = edited(&one, "c", Some(c)).expect("added");
        assert_eq!(two, format!("{one}{c}\n"));
        let other = "b = { path = \"x\" }";
        let replaced = edited(&two, "b", Some(other)).expect("replaced");
        assert_eq!(replaced, two.replace(b, other));
        assert_eq!(edited(&two, "c", None).expect("removed"), one);
        assert!(edited(head, "b", None).is_err());
        let windows = format!("{head}[dependencies] # all\n").replace('\n', "\r\n");
        let added = edited(&windows, "b", Some(b)).expect("added");
        assert_eq!(added, format!("{windows}{b}\r\n"));
    }

    #[test]
    fn ways_from_one_folder_to_another() {
        let way = |a: &str, b: &str| relative(Path::new(a), Path::new(b));
        assert_eq!(way("/a/app", "/a/lib"), "../lib");
        assert_eq!(way("/a/app", "/a/app/dep/x"), "dep/x");
    }
}
