//! `graft` command line. It says nothing when everything went well, and reports errors as
//! short text on the error output, or as JSON on the standard output with `--json`.
//! Exit codes: 0 ok, 1 the program has errors, 2 usage or I/O problem.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use graft::diag::{report_human, report_json, Diagnostic};
use graft::hash::to_hex;
use graft::json::escape;
use graft::parser::ParsedFile;
use graft::repair::{repair, understand, Repaired};
use graft::serve::{OpenError, Session};
use graft::testing::{self, TestError};
use graft::{
    ast, bench_gen, build, check, guide, link, lsp, macros, mcp, optimize, package, patch, printer,
    project, serve,
};

const USAGE: &str = "\
graft - a compiled language for code that AI agents write

usage:
  graft check <file|dir> [--fix] [--json] [--time]
                                                  look for errors
  graft build <file|dir> [-o out] [--target windows|linux] [--release] [--fix] [--json] [--time]
                                                  check, compile and link an x86-64 executable;
                                                  --release takes more care for a program that
                                                  runs faster
  graft run [--release] [--fix] <file|dir> [--] [args..]
                                                  build and run at once; inside of a project
                                                  `graft run -- args..`
  graft run --hot [--json] <file|dir> [args..]    the same, and every change of the files goes to
                                                  the running program without starting it again
  graft test <file|dir> [name] [--fix] [--json]  run every `test_..` function, or those whose
                                                  name contains `name`
  graft fmt <file|dir> [--write|--check]          canonical text (stdout by default)
  graft tree <file|dir>                           node paths, kinds, values and hashes
  graft patch <file|dir> <patch.json|-> [--dry-run] [--json]
                                                  apply a structured patch (replace|insert|delete)
  graft fix <file|dir> [--dry-run] [--json]      apply the fixes `graft check` is sure of until
                                                  none is left, then report what remains
  graft serve                                     keep a project in memory; JSON lines on stdin/stdout
  graft ide <file|dir> [--port N] [--no-open]     edit, check and run a project in the browser
  graft mcp                                       a server of the Model Context Protocol, for
                                                  assistants: guide, check, run, test
  graft lsp                                       the language server for editors, on stdin/stdout
  graft gen-bench <functions> <dir>               write a synthetic project for timing
  graft new [--lib] <name>                        a new project; `graft init` in a folder
  graft add <path|git-url> [--tag t|--rev c|--branch b]
  graft remove <name> | graft update              the dependencies in graft.toml, locked
                                                  in graft.lock
  graft guide [topic|list|examples [name]]        the language on one page, its topics and
                                                  example programs, without a network
  graft --version                                 the version of the compiler

  In a folder with a graft.toml the path can be left out, as in `graft run`.

  What is plain, such as a missing `mut` or a value that has to be copied, is read as it is
  meant, with a note. With --fix the fixes the compiler is sure of go into the files first, a
  line for each, and the command goes on with what is right then.
  With --json errors come as JSON, with the patches that fix them, and so does the result.
";

/// The function a program starts with.
const MAIN: &str = "main";

struct Args {
    positional: Vec<String>,
    flags: Vec<String>,
    /// Options that take a value, with it.
    values: Vec<(String, String)>,
}

/// The options that are followed by a value.
const WITH_VALUE: [&str; 3] = ["-o", "--target", "--port"];

impl Args {
    /// Reads what follows a command. `usage` names the options there are, and `most` is
    /// how many other arguments it takes at most; what is one too many or not known was
    /// meant for something, so it is an error.
    fn parse(args: &[String], usage: &str, most: usize) -> Result<Args, i32> {
        let wrong = |what: String| {
            eprintln!("{what}\nusage: {usage}");
            Err(2)
        };
        let is_known = |flag: &str| {
            let mut words = usage.split([' ', '[', ']', '|']);
            words.any(|w| w == flag)
        };
        let mut a = Args {
            positional: Vec::new(),
            flags: Vec::new(),
            values: Vec::new(),
        };
        let mut it = args.iter();
        while let Some(x) = it.next() {
            if x == "-" || !x.starts_with('-') {
                a.positional.push(x.clone());
                continue;
            }
            let (flag, given) = match x.split_once('=') {
                Some((flag, value)) => (flag, Some(value.to_string())),
                None => (x.as_str(), None),
            };
            if !is_known(flag) {
                return wrong(format!("unknown option `{flag}`"));
            }
            if !WITH_VALUE.contains(&flag) {
                if given.is_some() {
                    return wrong(format!("`{flag}` takes no value"));
                }
                a.flags.push(flag.to_string());
                continue;
            }
            match given.or_else(|| it.next().cloned()) {
                Some(value) => a.values.push((flag.to_string(), value)),
                None => return wrong(format!("`{flag}` needs a value")),
            }
        }
        match a.positional.get(most) {
            Some(extra) => wrong(format!("one argument too many: `{extra}`")),
            None => Ok(a),
        }
    }

    fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|f| f == flag)
    }

    fn value(&self, flag: &str) -> Option<&str> {
        let mut given = self.values.iter().rev();
        given.find(|(f, _)| f == flag).map(|(_, v)| v.as_str())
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
    // What follows the path of `graft run` is for the program.
    let own = if args.first().is_some_and(|c| c == "run") {
        1
    } else {
        args.len()
    };
    JSON.store(args[..own].iter().any(|a| a == "--json"), Ordering::Relaxed);
    match args.first().map(String::as_str) {
        Some("check") => cmd_check(&args[1..]),
        Some("build") => cmd_build(&args[1..]),
        Some("run") => cmd_run(&args[1..]),
        Some("test") => cmd_test(&args[1..]),
        Some("fmt") => cmd_fmt(&args[1..]),
        Some("tree") => cmd_tree(&args[1..]),
        Some("patch") => cmd_patch(&args[1..]),
        Some("fix") => cmd_fix(&args[1..]),
        Some("serve") => match Args::parse(&args[1..], "graft serve", 0) {
            Ok(_) => cmd_serve(),
            Err(code) => code,
        },
        Some("mcp") => done(
            match mcp::serve(std::io::stdin().lock(), std::io::stdout().lock()) {
                Ok(()) => Ok(0),
                Err(e) => Err(fail(&e.to_string())),
            },
        ),
        Some("ide") => cmd_ide(&args[1..]),
        Some(command @ ("new" | "init" | "add" | "remove" | "update")) => {
            match package::cli::run(command, &args[1..]) {
                Ok(()) => 0,
                Err(e) => fail(&e),
            }
        }
        // Editors add `--stdio` of their own accord.
        Some("lsp") => match Args::parse(&args[1..], "graft lsp [--stdio]", 0) {
            Ok(_) => lsp::serve(),
            Err(code) => code,
        },
        Some("gen-bench") => cmd_gen_bench(&args[1..]),
        Some("guide") => guide::run(&args[1..]),
        Some("-h" | "--help" | "help") | None => {
            print!("{USAGE}");
            0
        }
        Some("-V" | "--version" | "version") => {
            println!("graft {}", env!("CARGO_PKG_VERSION"));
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

/// Whether the command was given `--json`.
static JSON: AtomicBool = AtomicBool::new(false);

fn fail(message: &str) -> i32 {
    if JSON.load(Ordering::Relaxed) {
        println!("{{\"ok\":false,\"error\":{}}}", escape(message));
    } else {
        eprintln!("error: {message}");
    }
    2
}

fn print_diags(diags: &[Diagnostic], as_text: bool) {
    if !as_text {
        println!("{}", report_json(diags));
    } else if !diags.is_empty() {
        eprintln!("{}", report_human(diags));
    }
}

/// The arguments of a command that starts with a file or a folder, and that path.
fn with_path(args: &[String], usage: &str, most: usize) -> Result<(Args, String), i32> {
    let a = Args::parse(args, usage, most)?;
    // Inside of a project the path may be left out.
    let given = a.positional.first().cloned();
    match given.or_else(package::find_above) {
        Some(path) => Ok((a, path)),
        None => {
            eprintln!("usage: {usage}");
            Err(2)
        }
    }
}

/// Loads the project and runs the semantic check unless there are syntax errors. With `fix`
/// what the errors are sure of is put right first. Without it, and for a person, what is
/// plain is read as it is meant, and the files stay as they are.
fn load_and_check(path: &str, fix: bool) -> Result<(project::Project, Vec<Diagnostic>), String> {
    let (proj, mut diags) = project::load(Path::new(path))?;
    if !diags.is_empty() {
        return Ok((proj, diags));
    }
    diags = check::check_project(&proj);
    if !diags.iter().any(is_sure) || !fix && JSON.load(Ordering::Relaxed) {
        return Ok((proj, diags));
    }
    if !fix {
        return Ok(read_as_meant(path, proj, diags, false));
    }
    let Ok(mut session) = Session::open(Path::new(path)) else {
        return Ok((proj, diags));
    };
    let fixed = repair(&mut session);
    let saved = session.save()?;
    for f in &fixed {
        eprintln!("{}", told(f));
    }
    if let Some(note) = session.note_on_macros(&saved) {
        eprintln!("note: {note}");
    }
    load_and_check(path, false)
}

/// Whether the compiler is sure of how to put it right.
fn is_sure(d: &Diagnostic) -> bool {
    d.fix.as_ref().is_some_and(|f| f.sure)
}

/// The project with what is plain put right in memory, if no error is left then. Otherwise
/// the errors that are more than that. With `tells` a note says what that was; a program that
/// runs says nothing but what it prints itself.
fn read_as_meant(
    path: &str,
    proj: project::Project,
    diags: Vec<Diagnostic>,
    tells: bool,
) -> (project::Project, Vec<Diagnostic>) {
    let Ok(mut session) = Session::open(Path::new(path)) else {
        return (proj, diags);
    };
    let (is_right, fixed) = understand(&mut session);
    if !is_right {
        let left = session.diagnostics();
        let is_left = |d: &&Diagnostic| {
            let same = |l: &Diagnostic| l.code == d.code && l.message == d.message;
            left.iter().any(same)
        };
        let shown: Vec<Diagnostic> = diags.iter().filter(is_left).cloned().collect();
        return (proj, if shown.is_empty() { diags } else { shown });
    }
    if tells {
        // The first check has the lines of the file, and one fix can lead to the next.
        const SHOWN: usize = 1;
        let mut said: Vec<String> = Vec::new();
        for d in &diags {
            let how = d
                .fix
                .as_ref()
                .map_or(d.message.as_str(), |f| f.description.as_str());
            said.push(format!("line {}: {how}", d.start.line));
        }
        let more = fixed.len().max(said.len()).saturating_sub(SHOWN);
        said.truncate(SHOWN);
        if more > 0 {
            said.push(format!("{more} more"));
        }
        eprintln!(
            "note: read as meant, nothing to do ({}); --fix writes it down",
            said.join(" and ")
        );
    }
    (session.into_project(), Vec::new())
}

/// What was put right, in a line.
fn told(f: &Repaired) -> String {
    let d = &f.diagnostic;
    format!(
        "fixed {}:{} [{}]: {}",
        d.file, d.start.line, d.code, f.description
    )
}

fn cmd_check(args: &[String]) -> i32 {
    let usage = "graft check <file|dir> [--fix] [--json] [--time]";
    let (a, path) = match with_path(args, usage, 1) {
        Ok(x) => x,
        Err(code) => return code,
    };
    if a.has("--fix") {
        return match load_and_check(&path, true) {
            Err(e) => fail(&e),
            Ok((proj, diags)) => report(&proj, &diags, !a.has("--json")),
        };
    }
    let t0 = Instant::now();
    let (mut proj, mut diags) = match project::load(Path::new(&path)) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    let t_load = t0.elapsed();
    if diags.is_empty() {
        diags = check::check_project(&proj);
        if diags.iter().any(is_sure) && !a.has("--json") {
            (proj, diags) = read_as_meant(&path, proj, diags, true);
        }
    }
    let elapsed = t0.elapsed();
    let code = report(&proj, &diags, !a.has("--json"));
    if a.has("--time") {
        eprintln!(
            "time: read+parse {t_load:?}, check {:?}, total {elapsed:?}",
            elapsed - t_load
        );
    }
    release_at_exit(proj);
    code
}

/// Says what is wrong with a project. A program without errors is compiled as well: what a
/// function of the library can't do with a type shows only there.
fn report(proj: &project::Project, diags: &[Diagnostic], as_text: bool) -> i32 {
    if diags.is_empty() && proj.items.iter().any(|i| i.val == MAIN) {
        let sigs = check::signatures_of(proj);
        if let Err(why) = build::compile(link::Os::host(), &proj.items, &sigs, MAIN) {
            fail(&why);
            return 1;
        }
    }
    print_diags(diags, as_text);
    i32::from(!diags.is_empty())
}

fn default_output(path: &Path, os: link::Os) -> PathBuf {
    let ext = os.exe_extension();
    if let Some(named) = package::output_of(path) {
        named.with_extension(ext)
    } else if path.is_dir() {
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
    let usage =
        "graft build <file|dir> [-o out] [--target windows|linux] [--release] [--fix] [--json] [--time]";
    let (a, path) = match with_path(args, usage, 1) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let os = match a.value("--target").map(link::Os::parse) {
        None => link::Os::host(),
        Some(Some(os)) => os,
        Some(None) => return fail("unknown target: use `windows` or `linux`"),
    };
    let t0 = Instant::now();
    let (proj, mut diags) = match load_and_check(&path, a.has("--fix")) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if diags.is_empty() {
        diags.extend(check::check_main(&proj));
    }
    if !diags.is_empty() {
        print_diags(&diags, !a.has("--json"));
        return 1;
    }
    let t_check = t0.elapsed();
    let sigs = check::signatures_of(&proj);
    let is_release = a.has("--release");
    let optimized;
    let items = if is_release {
        optimized = optimize::program(&proj.items, MAIN);
        &optimized
    } else {
        &proj.items
    };
    let compiled = match is_release {
        true => build::compile_release(os, items, &sigs, MAIN),
        false => build::compile(os, items, &sigs, MAIN),
    };
    let code = match compiled {
        Ok(code) => code,
        Err(e) => return fail(&format!("codegen failed: {e}")),
    };
    let t_gen = t0.elapsed();
    let exe = match code.link(project::file_names(&proj.files)) {
        Ok(x) => x,
        Err(e) => return fail(&format!("link failed: {e}")),
    };
    let out_path = a
        .value("-o")
        .map(PathBuf::from)
        .unwrap_or_else(|| default_output(Path::new(&path), os));
    if let Err(e) = link::write_executable(&out_path, &exe, os) {
        return fail(&format!("cannot write `{}`: {e}", out_path.display()));
    }
    let t_total = t0.elapsed();
    if a.has("--json") {
        println!(
            "{{\"ok\":true,\"output\":{},\"bytes\":{},\"functions\":{}}}",
            escape(&out_path.display().to_string()),
            exe.len(),
            match is_release {
                true => code.count_of(items),
                false => items.len(),
            }
        );
    }
    if a.has("--time") {
        eprintln!("time: check {t_check:?}, +codegen {t_gen:?}, +link+write {t_total:?}");
    }
    release_at_exit(proj);
    0
}

/// Checks a project that is to be run, and hands on its errors.
fn load_to_run(path: &str, fix: bool) -> Result<project::Project, i32> {
    match load_and_check(path, fix) {
        Err(e) => Err(fail(&e)),
        Ok((proj, diags)) if diags.is_empty() => Ok(proj),
        Ok((_, diags)) => {
            print_diags(&diags, true);
            Err(1)
        }
    }
}

/// `graft run`: everything after the path belongs to the program, and its exit code
/// is the one of the command.
fn cmd_run(args: &[String]) -> i32 {
    let flags = args
        .iter()
        .take_while(|a| a.len() > 2 && a.starts_with("--"));
    let (flags, args) = args.split_at(flags.count());
    let has = |name: &str| flags.iter().any(|f| f == name);
    let known = ["--fix", "--hot", "--json", "--release"];
    let is_fine = flags.iter().all(|f| known.contains(&f.as_str()));
    let without_path = args.first().is_none_or(|a| a == "--");
    let here = without_path.then(package::find_above).flatten();
    let path = match without_path {
        true => here.as_ref().map(|p| (p, args)),
        false => args.split_first(),
    };
    let path = path.filter(|(p, _)| is_fine && !p.starts_with('-'));
    let goes_together = (has("--hot") || !has("--json")) && !(has("--hot") && has("--release"));
    let Some((path, rest)) = path.filter(|_| goes_together) else {
        eprintln!("usage: graft run [--release] [--fix] [--hot [--json]] <file|dir> [--] [args..]");
        return 2;
    };
    // `--` ends what is for `graft`, as with `cargo run`.
    let rest = rest.strip_prefix(&["--".to_string()]).unwrap_or(rest);
    let fix = has("--fix");
    if has("--hot") {
        // Its errors are told in JSON, but what is plain is read as it is meant all the same.
        let load = || match load_and_check(path, fix) {
            Ok((proj, diags)) if diags.is_empty() => {
                let entry = check::check_main(&proj).into_iter().collect();
                Ok((proj, entry))
            }
            loaded => loaded,
        };
        return match graft::hot::run(Path::new(path), rest, has("--json"), load) {
            Ok(code) => code,
            Err(why) => fail(&why),
        };
    }
    let proj = match load_to_run(path, fix) {
        Ok(p) => p,
        Err(code) => return code,
    };
    if let Some(d) = check::check_main(&proj) {
        eprintln!("{}", d.to_human());
        return 1;
    }
    let os = link::Os::host();
    let sigs = check::signatures_of(&proj);
    let compile = match has("--release") {
        true => build::compile_release,
        false => build::compile,
    };
    let image = compile(os, &proj.items, &sigs, MAIN)
        .and_then(|c| c.link(project::file_names(&proj.files)));
    let written = image.and_then(|i| {
        let scratch = testing::Scratch::new("run")?;
        link::write_executable(&scratch.exe, &i, os)
            .map_err(|e| format!("cannot write `{}`: {e}", scratch.exe.display()))?;
        Ok(scratch)
    });
    let scratch = match written {
        Ok(s) => s,
        Err(e) => return fail(&e),
    };
    let exe = scratch.exe.clone();
    let status = std::process::Command::new(&exe).args(rest).status();
    drop(scratch);
    release_at_exit(proj);
    match status {
        Ok(s) => s.code().unwrap_or(2),
        Err(e) => fail(&format!("cannot run `{}`: {e}", exe.display())),
    }
}

fn cmd_test(args: &[String]) -> i32 {
    let usage = "graft test <file|dir> [name] [--fix] [--json]";
    let (mut a, mut path) = match with_path(args, usage, 2) {
        Ok(x) => x,
        Err(code) => return code,
    };
    // Inside of a project `graft test name` means the tests with that name.
    if a.positional.len() == 1 && !Path::new(&path).exists() && !path.contains(['/', '\\', '.']) {
        if let Some(root) = package::find_above() {
            a.positional.insert(0, root.clone());
            path = root;
        }
    }
    let human = !a.has("--json");
    let (proj, diags) = match load_and_check(&path, a.has("--fix")) {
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

/// Every file of a file or folder with its tree, unless one has a syntax error.
fn load_trees(path: &str, human: bool) -> Result<Vec<(project::SourceFile, ParsedFile)>, i32> {
    let project::Loaded { files, parsed } =
        project::read_and_parse_own(Path::new(path)).map_err(|e| fail(&e))?;
    let mut trees = Vec::with_capacity(files.len());
    let mut diags = Vec::new();
    for (file, result) in files.into_iter().zip(parsed) {
        match result {
            Ok(tree) => trees.push((file, tree)),
            Err(all) => diags.extend(project::syntax_diags(&file, &all)),
        }
    }
    if diags.is_empty() {
        return Ok(trees);
    }
    print_diags(&diags, human);
    Err(1)
}

/// Prints the files, with their names when there may be several.
fn print_files(files: &[(String, String)], is_folder: bool) {
    for (path, text) in files {
        if is_folder {
            println!("// {path}");
        }
        print!("{text}");
    }
}

fn json_list<'a>(texts: impl Iterator<Item = &'a String>) -> String {
    let texts: Vec<String> = texts.map(|t| escape(t)).collect();
    texts.join(",")
}

fn done(result: Result<i32, i32>) -> i32 {
    result.unwrap_or_else(|code| code)
}

fn cmd_fmt(args: &[String]) -> i32 {
    let usage = "graft fmt <file|dir> [--write|--check] [--json]";
    let (a, path) = match with_path(args, usage, 1) {
        Ok(x) => x,
        Err(code) => return code,
    };
    done(format_files(&path, &a))
}

fn format_files(path: &str, a: &Args) -> Result<i32, i32> {
    let trees = load_trees(path, !a.has("--json"))?;
    let canonical = trees.iter().map(|(file, tree)| {
        let text = printer::print_items(tree.items.iter(), &tree.end_comments, &file.module);
        (file, text)
    });
    if !a.has("--check") && !a.has("--write") {
        let files: Vec<_> = canonical.map(|(f, text)| (f.path.clone(), text)).collect();
        print_files(&files, Path::new(path).is_dir());
        return Ok(0);
    }
    let mut changed = Vec::new();
    for (file, text) in canonical {
        // Read again, because a byte-order mark or a `\r` is a difference too.
        if fs::read_to_string(&file.path).is_ok_and(|now| now == text) {
            continue;
        }
        changed.push((file.path.clone(), text));
    }
    if a.has("--write") {
        project::write_all(&changed).map_err(|e| fail(&e))?;
        let is_written = |f: &&project::SourceFile| changed.iter().any(|(p, _)| *p == f.path);
        if let Some(note) = macros::note(trees.iter().map(|(file, _)| file).filter(is_written)) {
            eprintln!("note: {note}");
        }
    }
    let ok = a.has("--write") || changed.is_empty();
    let paths = changed.iter().map(|(path, _)| path);
    if a.has("--json") {
        println!("{{\"ok\":{ok},\"changed\":[{}]}}", json_list(paths));
    } else if !ok {
        paths.for_each(|path| println!("{path}"));
    }
    Ok(i32::from(!ok))
}

/// The text without what would end a column or a line of a table.
fn one_line(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
        .replace('\r', "\\r")
}

fn cmd_tree(args: &[String]) -> i32 {
    let usage = "graft tree <file|dir>";
    let (_, path) = match with_path(args, usage, 1) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let trees = match load_trees(&path, false) {
        Ok(t) => t,
        Err(code) => return code,
    };
    let mut out = String::from("path\tkind\tvalue\thash\tcomments\n");
    let mut names = std::collections::HashSet::new();
    let items = trees.iter().flat_map(|(_, tree)| &tree.items);
    for (i, item) in items.enumerate() {
        // The name stands for the first item that has it.
        let root = match names.insert(&item.val) {
            true => item.val.clone(),
            false => format!("#{i}"),
        };
        ast::walk(item, &root, &mut |path, n| {
            let comments = [n.comments.as_slice(), &n.end_comments].concat().join("\n");
            out.push_str(&format!(
                "{path}\t{}\t{}\t{}\t{}\n",
                n.kind.name(),
                one_line(&n.val),
                to_hex(n.hash()),
                one_line(&comments)
            ));
        });
    }
    print!("{out}");
    0
}

fn cmd_patch(args: &[String]) -> i32 {
    let usage = "graft patch <file|dir> <patch.json|-> [--dry-run] [--json]";
    let a = match Args::parse(args, usage, 2) {
        Ok(a) => a,
        Err(code) => return code,
    };
    let [path, patch_src] = a.positional.as_slice() else {
        eprintln!("usage: {usage}");
        return 2;
    };
    done(patch_files(path, patch_src, a.has("--dry-run")))
}

/// Applies a patch and writes the files it changes.
fn patch_files(path: &str, patch_src: &str, dry_run: bool) -> Result<i32, i32> {
    let text = if patch_src == "-" {
        std::io::read_to_string(std::io::stdin()).map_err(|e| format!("cannot read stdin: {e}"))
    } else {
        fs::read_to_string(patch_src).map_err(|e| format!("cannot read `{patch_src}`: {e}"))
    };
    let ops = text
        .and_then(|t| patch::parse_patch(&t))
        .map_err(|e| fail(&e))?;
    let mut session = open_session(path, false)?;
    if let Err(e) = session.patch(&ops) {
        fail(&e);
        return Err(1);
    }
    if dry_run {
        print_files(&session.unsaved(), Path::new(path).is_dir());
        return Ok(0);
    }
    let files = session.save().map_err(|e| fail(&e))?;
    if JSON.load(Ordering::Relaxed) {
        println!(
            "{{\"ok\":true,\"applied\":{},\"files\":[{}]}}",
            ops.len(),
            json_list(files.iter())
        );
    }
    Ok(0)
}

fn open_session(path: &str, human: bool) -> Result<Session, i32> {
    Session::open(Path::new(path)).map_err(|e| match e {
        OpenError::Io(e) => fail(&e),
        OpenError::Syntax(diags) => {
            print_diags(&diags, human);
            1
        }
    })
}

fn cmd_fix(args: &[String]) -> i32 {
    let usage = "graft fix <file|dir> [--dry-run] [--json]";
    let (a, path) = match with_path(args, usage, 1) {
        Ok(x) => x,
        Err(code) => return code,
    };
    done(fix_files(&path, a.has("--dry-run"), !a.has("--json")))
}

/// Applies the fixes that the errors are sure of and reports the errors that remain.
fn fix_files(path: &str, dry_run: bool, human: bool) -> Result<i32, i32> {
    let mut session = open_session(path, human)?;
    let fixed = repair(&mut session);
    let left = session.diagnostics();
    if dry_run {
        print_files(&session.unsaved(), Path::new(path).is_dir());
        return Ok(i32::from(!left.is_empty()));
    }
    let files = session.save().map_err(|e| fail(&e))?;
    if let Some(note) = session.note_on_macros(&files) {
        eprintln!("note: {note}");
    }
    let files = json_list(files.iter());
    if human {
        for f in &fixed {
            println!("{}", told(f));
        }
        print_diags(&left, true);
    } else {
        let fixed: Vec<String> = fixed.iter().map(Repaired::to_json).collect();
        println!(
            "{{\"ok\":{},\"fixed\":[{}],\"files\":[{files}],{}}}",
            left.is_empty(),
            fixed.join(","),
            serve::diagnostics_json(&left)
        );
    }
    Ok(i32::from(!left.is_empty()))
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
    let usage = "graft ide <file|dir> [--port N] [--no-open]";
    let (a, path) = match with_path(args, usage, 1) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let port = match a.value("--port").map(str::parse::<u16>) {
        None => 0,
        Some(Ok(port)) => port,
        Some(Err(_)) => {
            eprintln!("--port needs a number\nusage: {usage}");
            return 2;
        }
    };
    let ide = match graft::ide::Ide::bind(Path::new(&path), port) {
        Ok(ide) => ide,
        Err(e) => {
            eprintln!("ide: {e}");
            return 2;
        }
    };
    let url = ide.url();
    println!("graft ide: {url}  (Ctrl+C to stop)");
    if !a.has("--no-open") {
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
    let usage = "graft gen-bench <functions> <dir>";
    let a = match Args::parse(args, usage, 2) {
        Ok(a) => a,
        Err(code) => return code,
    };
    let [n, dir] = a.positional.as_slice() else {
        eprintln!("usage: {usage}");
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
