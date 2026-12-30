//! Every program of `docs/cookbook` compiles, plain and with `--release`, and prints what
//! the file beside it says.
//!
//! `name.gft` is the program and `name.out` what it prints. `name.in`, if there, is its
//! standard input. `name.args`, if there, has the arguments of one run on each line, and
//! `name.out` holds what all the runs print, one after the other. The programs run in a
//! copy of `docs/cookbook/files`.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn cookbook() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/cookbook")
}

/// The names of the programs, without `.gft`, sorted.
fn recipes() -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(cookbook())
        .expect("the folder is there")
        .filter_map(|e| {
            let file = e.ok()?.file_name().into_string().ok()?;
            Some(file.strip_suffix(".gft")?.to_string())
        })
        .collect();
    all.sort();
    all
}

fn text(name: &str, ext: &str) -> Option<String> {
    let text = std::fs::read_to_string(cookbook().join(format!("{name}.{ext}"))).ok()?;
    Some(text.replace("\r\n", "\n"))
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("the folder is there") {
        let entry = entry.expect("an entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copied");
        }
    }
}

/// Builds the program, runs it as the files say, and returns what it printed.
fn printed(scratch: &Path, name: &str, release: bool) -> Result<String, String> {
    use std::io::Write;
    let tier = if release { "release" } else { "plain" };
    let folder = scratch.join(format!("{name}-{tier}"));
    copy_folder(&cookbook().join("files"), &folder);
    let exe = folder.join("recipe.exe");
    let mut build = Command::new(env!("CARGO_BIN_EXE_graft"));
    build
        .arg("build")
        .arg(cookbook().join(format!("{name}.gft")));
    if release {
        build.arg("--release");
    }
    let built = build.arg("-o").arg(&exe).output().expect("graft starts");
    let said = String::from_utf8_lossy(&built.stderr).into_owned();
    // A recipe is written so that there is nothing to remark on.
    if !built.status.success() || !said.is_empty() {
        return Err(format!("{name} {tier}: {said}"));
    }
    let input = text(name, "in").unwrap_or_default();
    let args = text(name, "args").unwrap_or_default();
    let mut runs: Vec<Vec<&str>> = args
        .lines()
        .map(|line| line.split_whitespace().collect())
        .collect();
    if runs.is_empty() {
        runs.push(Vec::new());
    }
    let mut out = String::new();
    for run in runs {
        let mut command = Command::new(&exe);
        command
            .args(&run)
            .current_dir(&folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child =
            graft::runner::start(&mut command).map_err(|e| format!("{name} {tier}: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            // A program need not read all of it.
            let _ = stdin.write_all(input.as_bytes());
        }
        let done = child.wait_with_output().map_err(|e| e.to_string())?;
        if !done.status.success() {
            let why = String::from_utf8_lossy(&done.stderr);
            return Err(format!("{name} {tier} {run:?}: {why}"));
        }
        out.push_str(&String::from_utf8_lossy(&done.stdout).replace("\r\n", "\n"));
    }
    Ok(out)
}

/// Recipes that are not run here, by their names with spaces between them: an antivirus can take
/// a small new program for a harmful one, and building it again and again makes that worse.
const LEFT_OUT: &str = "GRAFT_LEAVE_OUT";

#[test]
fn every_recipe_prints_what_it_should() {
    let mut names = recipes();
    assert!(names.len() >= 40, "only {} recipes", names.len());
    let left_out = std::env::var(LEFT_OUT).unwrap_or_default();
    let left_out: Vec<&str> = left_out.split_whitespace().collect();
    names.retain(|name| !left_out.contains(&name.as_str()));
    if !left_out.is_empty() {
        eprintln!("NOT RUN, as {LEFT_OUT} says: {}", left_out.join(", "));
    }
    let scratch = common::scratch_dir("cookbook");
    const THREADS: usize = 6;
    let check = |name: &String| {
        let want = text(name, "out").unwrap_or_default();
        [false, true]
            .into_iter()
            .filter_map(|release| match printed(&scratch, name, release) {
                Err(why) => Some(why),
                Ok(got) if got != want => Some(format!("{name} prints something else:\n{got}")),
                Ok(_) => None,
            })
            .collect::<Vec<String>>()
    };
    let check = &check;
    let wrong: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = names
            .chunks(names.len().div_ceil(THREADS))
            .map(|part| s.spawn(move || part.iter().flat_map(check).collect::<Vec<String>>()))
            .collect();
        let found = parts.into_iter().map(|p| p.join().expect("a thread ends"));
        found.flatten().collect()
    });
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Readers copy the style they see, so a recipe is in the form `graft fmt` writes, and
/// starts by saying what it does.
#[test]
fn every_recipe_is_canonical_and_says_what_it_does() {
    for name in recipes() {
        let source = text(&name, "gft").expect("the program");
        assert!(source.starts_with("// "), "{name} has no first comment");
        assert!(text(&name, "out").is_some(), "{name} has no .out");
        let checked = Command::new(env!("CARGO_BIN_EXE_graft"))
            .arg("fmt")
            .arg(cookbook().join(format!("{name}.gft")))
            .arg("--check")
            .status()
            .expect("graft starts");
        assert!(checked.success(), "{name} is not canonical");
    }
}

#[test]
fn the_tests_of_the_recipe_about_tests_pass() {
    let ran = Command::new(env!("CARGO_BIN_EXE_graft"))
        .arg("test")
        .arg(cookbook().join("tests-in-a-program.gft"))
        .output()
        .expect("graft starts");
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success(), "{said}");
}

/// The compiler carries the recipes with it, and none may be left out.
#[test]
fn the_guide_command_has_every_recipe() {
    let guide = |args: &[&str]| {
        let ran = Command::new(env!("CARGO_BIN_EXE_graft"))
            .arg("guide")
            .args(args)
            .output()
            .expect("graft starts");
        assert!(ran.status.success(), "{args:?}");
        String::from_utf8_lossy(&ran.stdout).replace("\r\n", "\n")
    };
    let listed = guide(&["examples"]);
    let listed: Vec<&str> = listed
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    assert_eq!(listed, recipes(), "see the list in src/guide.rs");
    for name in recipes() {
        assert_eq!(Some(guide(&["examples", &name])), text(&name, "gft"));
    }
}

/// The skill for coding agents holds the guide, and may not fall behind it.
#[test]
fn the_skill_has_the_guide_as_it_is() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs");
    let read = |file: &str| {
        let text = std::fs::read_to_string(docs.join(file)).expect("the page is there");
        text.replace("\r\n", "\n")
    };
    let guide = read("guide.md");
    let body = guide.split_once('\n').map_or("", |(_, rest)| rest);
    assert!(
        read("agents/SKILL.md").contains(body.trim()),
        "copy docs/guide.md into SKILL.md"
    );
}
