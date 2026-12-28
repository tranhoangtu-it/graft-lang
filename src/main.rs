//! `graft` command line. Output for machines is JSON on stdout; `--human` prints text.
//! Exit codes: 0 ok, 1 the program has errors, 2 usage or I/O problem.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use graft::diag::{report_human, report_json, Diagnostic};
use graft::hash::to_hex;
use graft::json::escape;
use graft::testing::{self, TestError};
use graft::{ast, bench_gen, build, check, link, optimize, parser, patch, printer, project, serve};

const USAGE: &str = "\
graft - a compiled language for code that AI agents write

usage:
  graft check <file|dir> [--human] [--time]       type/effect check, JSON diagnostics
  graft build <file|dir> [-o out] [--target windows|linux] [--release] [--time]
                                                  check, compile and link an x86-64 executable;
                                                  --release folds constants, inlines small
                                                  functions and drops what main never calls
  graft run <file|dir> [args..]                   build and run at once
  graft test <file|dir> [name] [--human]          run every `test_..` function, or those whose
                                                  name contains `name`
  graft fmt <file> [--write|--check]              canonical text (stdout by default)
  graft tree <file>                               node paths, kinds, values and hashes
  graft patch <file> <patch.json|-> [--dry-run]   apply a structured patch (replace|insert|delete)
  graft serve                                     keep a project in memory; JSON lines on stdin/stdout
  graft ide <file|dir> [--port N] [--no-open]     edit, check and run a project in the browser
  graft gen-bench <functions> <dir>               write a synthetic project for timing
";

/// The function a program starts with.
const MAIN: &str = "main";

struct Args {
    positional: Vec<String>,
    flags: Vec<String>,
    out: Option<String>,
    target: Option<String>,
}

impl Args {
    fn parse(args: &[String]) -> Args {
        let mut a = Args {
            positional: Vec::new(),
            flags: Vec::new(),
            out: None,
            target: None,
        };
        let mut it = args.iter();
        while let Some(x) = it.next() {
            if x == "-o" {
                a.out = it.next().cloned();
            } else if x == "--target" {
                a.target = it.next().cloned();
            } else if x == "-" || !x.starts_with('-') {
                a.positional.push(x.clone());
            } else {
                a.flags.push(x.clone());
            }
        }
        a
    }

    fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|f| f == flag)
    }
}

/// Deeply nested (but within-limit) programs recurse deeply in the tree walkers;
/// give them a large virtual stack. Only the pages actually used are committed.
const MAIN_STACK_BYTES: usize = 256 << 20;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let worker = std::thread::Builder::new()
        .stack_size(MAIN_STACK_BYTES)
        .spawn(move || run(&args));
    let code = match worker {
        Ok(handle) => handle.join().unwrap_or(2),
        Err(_) => 2,
    };
    std::process::exit(code);
}

fn run(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("check") => cmd_check(&args[1..]),
        Some("build") => cmd_build(&args[1..]),
        Some("run") => cmd_run(&args[1..]),
        Some("test") => cmd_test(&args[1..]),
        Some("fmt") => cmd_fmt(&args[1..]),
        Some("tree") => cmd_tree(&args[1..]),
        Some("patch") => cmd_patch(&args[1..]),
        Some("serve") => cmd_serve(),
        Some("ide") => cmd_ide(&args[1..]),
        Some("gen-bench") => cmd_gen_bench(&args[1..]),
        Some("-h" | "--help" | "help") | None => {
            print!("{USAGE}");
            0
        }
        Some(other) => {
            eprintln!("unknown command `{other}`\n\n{USAGE}");
            2
        }
    }
}

/// The process exits right after the command, so freeing millions of tree nodes
/// one by one would only delay the exit (measured: ~140 ms at 50,000 functions).
fn release_at_exit(proj: project::Project) {
    std::mem::forget(proj);
}

fn fail(message: &str) -> i32 {
    println!("{{\"ok\":false,\"error\":{}}}", escape(message));
    2
}

fn print_diags(diags: &[Diagnostic], human: bool) {
    if human {
        println!("{}", report_human(diags));
    } else {
        println!("{}", report_json(diags));
    }
}

fn first_path<'a>(a: &'a Args, usage: &str) -> Result<&'a String, i32> {
    a.positional.first().ok_or_else(|| {
        eprintln!("usage: {usage}");
        2
    })
}

/// Loads the project and runs the semantic check unless there are syntax errors.
fn load_and_check(path: &str) -> Result<(project::Project, Vec<Diagnostic>), String> {
    let (proj, mut diags) = project::load(Path::new(path))?;
    if diags.is_empty() {
        diags = check::check_project(&proj);
    }
    Ok((proj, diags))
}

fn cmd_check(args: &[String]) -> i32 {
    let a = Args::parse(args);
    let path = match first_path(&a, "graft check <file|dir> [--human] [--time]") {
        Ok(p) => p,
        Err(code) => return code,
    };
    let t0 = Instant::now();
    let (proj, mut diags) = match project::load(Path::new(path)) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    let t_load = t0.elapsed();
    if diags.is_empty() {
        diags = check::check_project(&proj);
    }
    let elapsed = t0.elapsed();
    print_diags(&diags, a.has("--human"));
    if a.has("--time") {
        eprintln!(
            "time: read+parse {t_load:?}, check {:?}, total {elapsed:?}",
            elapsed - t_load
        );
    }
    release_at_exit(proj);
    i32::from(!diags.is_empty())
}

fn default_output(path: &Path, os: link::Os) -> PathBuf {
    let ext = os.exe_extension();
    if path.is_dir() {
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("out");
        path.join(if ext.is_empty() {
            name.to_string()
        } else {
            format!("{name}.{ext}")
        })
    } else {
        path.with_extension(ext)
    }
}

fn cmd_build(args: &[String]) -> i32 {
    let a = Args::parse(args);
    let path = match first_path(
        &a,
        "graft build <file|dir> [-o out] [--target windows|linux] [--release] [--time]",
    ) {
        Ok(p) => p,
        Err(code) => return code,
    };
    let os = match a.target.as_deref().map(link::Os::parse) {
        None => link::Os::host(),
        Some(Some(os)) => os,
        Some(None) => return fail("unknown target: use `windows` or `linux`"),
    };
    let t0 = Instant::now();
    let (proj, mut diags) = match load_and_check(path) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if diags.is_empty() {
        diags.extend(check::check_main(&proj));
    }
    if !diags.is_empty() {
        print_diags(&diags, a.has("--human"));
        return 1;
    }
    let t_check = t0.elapsed();
    let sigs = check::signatures(&proj.items);
    let optimized;
    let items = if a.has("--release") {
        optimized = optimize::program(&proj.items, MAIN);
        &optimized
    } else {
        &proj.items
    };
    let code = match build::compile(os, items, &sigs, MAIN) {
        Ok(code) => code,
        Err(e) => return fail(&format!("codegen failed: {e}")),
    };
    let t_gen = t0.elapsed();
    let exe = match code.link(project::file_names(&proj.files)) {
        Ok(x) => x,
        Err(e) => return fail(&format!("link failed: {e}")),
    };
    let out_path = a
        .out
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| default_output(Path::new(path), os));
    if let Err(e) = link::write_executable(&out_path, &exe, os) {
        return fail(&format!("cannot write `{}`: {e}", out_path.display()));
    }
    let t_total = t0.elapsed();
    println!(
        "{{\"ok\":true,\"output\":{},\"bytes\":{},\"functions\":{}}}",
        escape(&out_path.display().to_string()),
        exe.len(),
        items.len()
    );
    if a.has("--time") {
        eprintln!("time: check {t_check:?}, +codegen {t_gen:?}, +link+write {t_total:?}");
    }
    release_at_exit(proj);
    0
}

/// Checks a project that is to be run, and hands on its errors.
fn load_to_run(path: &str) -> Result<project::Project, i32> {
    match load_and_check(path) {
        Err(e) => Err(fail(&e)),
        Ok((proj, diags)) if diags.is_empty() => Ok(proj),
        Ok((_, diags)) => {
            eprintln!("{}", report_human(&diags));
            Err(1)
        }
    }
}

/// `graft run`: everything after the path belongs to the program, and its exit code
/// is the one of the command.
fn cmd_run(args: &[String]) -> i32 {
    let Some((path, rest)) = args.split_first() else {
        eprintln!("usage: graft run <file|dir> [args..]");
        return 2;
    };
    let proj = match load_to_run(path) {
        Ok(p) => p,
        Err(code) => return code,
    };
    if let Some(d) = check::check_main(&proj) {
        eprintln!("{}", d.to_human());
        return 1;
    }
    let os = link::Os::host();
    let sigs = check::signatures(&proj.items);
    let image = build::compile(os, &proj.items, &sigs, MAIN)
        .and_then(|c| c.link(project::file_names(&proj.files)));
    let exe = testing::scratch_file("run");
    let written = image.and_then(|i| {
        link::write_executable(&exe, &i, os)
            .map_err(|e| format!("cannot write `{}`: {e}", exe.display()))
    });
    if let Err(e) = written {
        return fail(&e);
    }
    let status = std::process::Command::new(&exe).args(rest).status();
    // Best effort: it is in the folder for temporary files.
    let _ = fs::remove_file(&exe);
    release_at_exit(proj);
    match status {
        Ok(s) => s.code().unwrap_or(2),
        Err(e) => fail(&format!("cannot run `{}`: {e}", exe.display())),
    }
}

fn cmd_test(args: &[String]) -> i32 {
    let a = Args::parse(args);
    let path = match first_path(&a, "graft test <file|dir> [name] [--human]") {
        Ok(p) => p,
        Err(code) => return code,
    };
    let human = a.has("--human");
    let (proj, diags) = match load_and_check(path) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if !diags.is_empty() {
        print_diags(&diags, human);
        return 1;
    }
    let filter = a.positional.get(1).map_or("", String::as_str);
    match testing::run(proj, filter) {
        Ok(outcomes) if human => {
            println!("{}", testing::report_human(&outcomes));
            i32::from(outcomes.iter().any(|o| o.error.is_some()))
        }
        Ok(outcomes) => {
            println!("{{{}}}", testing::report_json(&outcomes));
            i32::from(outcomes.iter().any(|o| o.error.is_some()))
        }
        Err(TestError::Diagnostics(diags)) => {
            print_diags(&diags, human);
            1
        }
        Err(TestError::Failed(e)) => fail(&e),
    }
}

fn read_source(path: &str) -> Result<String, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("cannot read `{path}`: {e}"))?;
    Ok(raw.trim_start_matches('\u{feff}').to_string())
}

fn parse_source(path: &str, text: &str) -> Result<parser::ParsedFile, Box<Diagnostic>> {
    parser::parse_file(text, 0).map_err(|e| Box::new(project::syntax_diag(path, text, &e)))
}

fn cmd_fmt(args: &[String]) -> i32 {
    let a = Args::parse(args);
    let path = match first_path(&a, "graft fmt <file> [--write|--check]") {
        Ok(p) => p,
        Err(code) => return code,
    };
    let text = match read_source(path) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    let parsed = match parse_source(path, &text) {
        Ok(p) => p,
        Err(d) => {
            print_diags(&[*d], a.has("--human"));
            return 1;
        }
    };
    let canonical = printer::print_file(&parsed.items, &parsed.end_comments);
    if a.has("--check") {
        return i32::from(canonical != text);
    }
    if a.has("--write") {
        if canonical != text {
            if let Err(e) = fs::write(path, &canonical) {
                return fail(&format!("cannot write `{path}`: {e}"));
            }
        }
        return 0;
    }
    print!("{canonical}");
    0
}

fn cmd_tree(args: &[String]) -> i32 {
    let a = Args::parse(args);
    let path = match first_path(&a, "graft tree <file>") {
        Ok(p) => p,
        Err(code) => return code,
    };
    let text = match read_source(path) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    let parsed = match parse_source(path, &text) {
        Ok(p) => p,
        Err(d) => {
            print_diags(&[*d], false);
            return 1;
        }
    };
    let mut out = String::from("path\tkind\tvalue\thash\n");
    for f in &parsed.items {
        ast::walk(f, &f.val, &mut |path, n| {
            out.push_str(&format!(
                "{path}\t{}\t{}\t{}\n",
                n.kind.name(),
                n.val,
                to_hex(n.hash())
            ));
        });
    }
    print!("{out}");
    0
}

fn cmd_patch(args: &[String]) -> i32 {
    let a = Args::parse(args);
    let (Some(path), Some(patch_src)) = (a.positional.first(), a.positional.get(1)) else {
        eprintln!("usage: graft patch <file> <patch.json|-> [--dry-run]");
        return 2;
    };
    let text = match read_source(path) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    let patch_text = if patch_src == "-" {
        let mut s = String::new();
        if let Err(e) = std::io::stdin().read_to_string(&mut s) {
            return fail(&format!("cannot read stdin: {e}"));
        }
        s
    } else {
        match fs::read_to_string(patch_src) {
            Ok(s) => s,
            Err(e) => return fail(&format!("cannot read `{patch_src}`: {e}")),
        }
    };
    let parsed = match parse_source(path, &text) {
        Ok(p) => p,
        Err(d) => {
            print_diags(&[*d], false);
            return 1;
        }
    };
    let ops = match patch::parse_patch(&patch_text) {
        Ok(o) => o,
        Err(e) => return fail(&e),
    };
    let items = match patch::apply_all(&parsed.items, &ops) {
        Ok(i) => i,
        Err(e) => {
            println!("{{\"ok\":false,\"error\":{}}}", escape(&e));
            return 1;
        }
    };
    let canonical = printer::print_file(&items, &parsed.end_comments);
    if a.has("--dry-run") {
        print!("{canonical}");
        return 0;
    }
    if let Err(e) = fs::write(path, &canonical) {
        return fail(&format!("cannot write `{path}`: {e}"));
    }
    println!(
        "{{\"ok\":true,\"applied\":{},\"file\":{}}}",
        ops.len(),
        escape(path)
    );
    0
}

fn cmd_serve() -> i32 {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    match serve::serve(stdin.lock(), stdout.lock()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("serve: {e}");
            2
        }
    }
}

fn cmd_ide(args: &[String]) -> i32 {
    let usage = "usage: graft ide <file|dir> [--port N] [--no-open]";
    let mut path = None;
    let mut port = 0u16;
    let mut open = true;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--no-open" => open = false,
            "--port" => match it.next().and_then(|p| p.parse().ok()) {
                Some(p) => port = p,
                None => {
                    eprintln!("--port needs a number\n{usage}");
                    return 2;
                }
            },
            other if other.starts_with("--") => {
                eprintln!("unknown flag `{other}`\n{usage}");
                return 2;
            }
            other => path = Some(other),
        }
    }
    let Some(path) = path else {
        eprintln!("{usage}");
        return 2;
    };
    let ide = match graft::ide::Ide::bind(Path::new(path), port) {
        Ok(ide) => ide,
        Err(e) => {
            eprintln!("ide: {e}");
            return 2;
        }
    };
    let url = ide.url();
    println!("graft ide: {url}  (Ctrl+C to stop)");
    if open {
        open_in_browser(&url);
    }
    match ide.serve() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("ide: {e}");
            2
        }
    }
}

/// Best effort: the URL is printed either way.
fn open_in_browser(url: &str) {
    #[cfg(windows)]
    let started = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(not(windows))]
    let started = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(e) = started {
        eprintln!("ide: cannot open a browser ({e}); open {url} yourself");
    }
}

fn cmd_gen_bench(args: &[String]) -> i32 {
    let a = Args::parse(args);
    let (Some(n), Some(dir)) = (a.positional.first(), a.positional.get(1)) else {
        eprintln!("usage: graft gen-bench <functions> <dir>");
        return 2;
    };
    let Ok(n) = n.parse::<usize>() else {
        eprintln!("`{n}` is not a number");
        return 2;
    };
    match bench_gen::generate(n, Path::new(dir)) {
        Ok(()) => {
            println!("{{\"ok\":true,\"functions\":{n},\"dir\":{}}}", escape(dir));
            0
        }
        Err(e) => fail(&format!("cannot write `{dir}`: {e}")),
    }
}
