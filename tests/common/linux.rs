//! Runs Linux executables for the tests: directly on a Linux host, through WSL
//! on Windows. Many programs go through one shell, because starting WSL costs
//! far more than running a small program.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use super::Ran;

/// A program that runs longer than this many seconds is killed and reports 124.
const PROGRAM_SECONDS: u32 = 30;

const RUN_SCRIPT: &str = r#"set -u
src=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
cp "$src"/*.elf "$work"/
cd "$work"
for f in *.elf; do
  name=${f%.elf}
  chmod +x "$f"
  mkdir "$name.d"
  (cd "$name.d" && timeout __SECONDS__ sh -c '__LIMIT__ exec "$1"' sh "../$f" > "../$name.out" 2> "../$name.err" < "$src/$name.in")
  echo $? > "$name.code"
done
cp "$work"/*.out "$work"/*.err "$work"/*.code "$src"/
rm -rf "$work"
"#;

/// A command that starts a shell able to run Linux programs. WSL's default
/// distribution does the work on Windows.
fn shell() -> Command {
    if cfg!(windows) {
        let mut c = Command::new("wsl.exe");
        c.arg("bash");
        c
    } else {
        Command::new("bash")
    }
}

/// Whether Linux programs can run here. When `GRAFT_REQUIRE_LINUX` is set, a
/// machine that cannot is a failure rather than a skip.
pub fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    let ok = *AVAILABLE.get_or_init(|| {
        shell()
            .args(["-c", "echo graft"])
            .output()
            .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains("graft"))
            .unwrap_or(false)
    });
    if !ok && std::env::var_os("GRAFT_REQUIRE_LINUX").is_some() {
        panic!("GRAFT_REQUIRE_LINUX is set, but no Linux shell (bash, or WSL on Windows) works");
    }
    ok
}
/// `C:\a\b` becomes `/mnt/c/a/b`, the way WSL mounts Windows drives.
fn wsl_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(drive), Some(':')) if drive.is_ascii_alphabetic() => {
            format!("/mnt/{}{}", drive.to_ascii_lowercase(), &text[2..])
        }
        _ => text,
    }
}

fn shell_path(path: &Path) -> String {
    if cfg!(windows) {
        wsl_path(path)
    } else {
        path.to_string_lossy().into_owned()
    }
}

fn scratch_dir() -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "graft-linux-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Runs every image as a Linux program; returns each one's stdout and exit
/// code, in order. A program killed by a signal reports 128 plus the signal.
pub fn run_all(images: &[Vec<u8>]) -> Vec<(String, i32)> {
    run_all_limited(images, None)
}

pub fn run_all_limited(images: &[Vec<u8>], kib: Option<u64>) -> Vec<(String, i32)> {
    run_all_full(images, kib)
        .into_iter()
        .map(|ran| (ran.out, ran.code))
        .collect()
}

/// Like `run_all_limited` with everything a program wrote.
pub fn run_all_full(images: &[Vec<u8>], kib: Option<u64>) -> Vec<Ran> {
    let jobs: Vec<Job> = images
        .iter()
        .map(|image| Job {
            image: image.clone(),
            stdin: String::new(),
        })
        .collect();
    run_jobs(&jobs, kib)
}

/// A program and what it is given to read.
pub struct Job {
    pub image: Vec<u8>,
    pub stdin: String,
}

/// Runs the programs, each in an empty folder of its own, with the address space of
/// each one capped at `kib` kibibytes when given. A program that outgrows the cap
/// fails to map more memory, which the runtime reports as a trap. The cap covers only
/// the program: tools such as `chmod` may need more than that to load the C library.
pub fn run_jobs(jobs: &[Job], kib: Option<u64>) -> Vec<Ran> {
    let dir = scratch_dir();
    for (i, job) in jobs.iter().enumerate() {
        std::fs::write(dir.join(format!("t{i}.elf")), &job.image).expect("write elf");
        std::fs::write(dir.join(format!("t{i}.in")), &job.stdin).expect("write input");
    }
    let script = dir.join("run.sh");
    std::fs::write(
        &script,
        RUN_SCRIPT
            .replace("__SECONDS__", &PROGRAM_SECONDS.to_string())
            .replace(
                "__LIMIT__",
                &kib.map(|k| format!("ulimit -v {k};")).unwrap_or_default(),
            ),
    )
    .expect("write script");
    let status = shell()
        .arg(shell_path(&script))
        .status()
        .expect("start the Linux shell");
    assert!(status.success(), "the Linux runner script failed: {status}");
    let results = (0..jobs.len())
        .map(|i| {
            let text = |ext: &str| {
                let bytes = std::fs::read(dir.join(format!("t{i}.{ext}"))).expect("program output");
                String::from_utf8_lossy(&bytes).into_owned()
            };
            let code = std::fs::read_to_string(dir.join(format!("t{i}.code")))
                .expect("program exit code")
                .trim()
                .parse()
                .expect("numeric exit code");
            Ran {
                out: text("out"),
                err: text("err"),
                code,
            }
        })
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    results
}

/// Runs one image.
pub fn run_one(image: &[u8]) -> (String, i32) {
    run_all(&[image.to_vec()]).remove(0)
}

/// Runs one image with its address space capped at `kib` kibibytes.
pub fn run_one_limited(image: &[u8], kib: u64) -> (String, i32) {
    run_all_limited(&[image.to_vec()], Some(kib)).remove(0)
}
