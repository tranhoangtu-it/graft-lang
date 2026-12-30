//! Projects of several files, handled by the `graft` command itself the way a person
//! or an agent uses it.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use graft::json::{self, Json};

struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str, files: &[(&str, &str)]) -> Folder {
        let folder = Folder(common::scratch_dir(tag));
        for (name, text) in files {
            let path = folder.0.join(name);
            let parent = path.parent().expect("a folder");
            std::fs::create_dir_all(parent).expect("make a folder");
            std::fs::write(path, text).expect("write a file");
        }
        folder
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).expect("read a file")
    }

    fn graft(&self, args: &[&str]) -> Output {
        graft(&self.0, args, "")
    }

    /// The JSON a command prints about the whole folder.
    fn reply(&self, args: &[&str]) -> Json {
        let out = stdout(&self.graft(&[args, &["--json"]].concat()));
        json::parse(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"))
    }

    fn errors(&self) -> Vec<(String, String, Option<String>)> {
        let reply = self.reply(&["check", "."]);
        let list = reply.get("diagnostics").and_then(Json::as_arr);
        list.expect("diagnostics")
            .iter()
            .map(|d| {
                let fix = d.get("fix").map(|f| text(f, "description"));
                (text(d, "code"), text(d, "message"), fix)
            })
            .collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn graft(folder: &Path, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_graft"))
        .args(args)
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start graft");
    let mut input = child.stdin.take().expect("its input");
    input.write_all(stdin.as_bytes()).expect("give it input");
    drop(input);
    child.wait_with_output().expect("wait for graft")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n")
}

fn text(j: &Json, key: &str) -> String {
    let s = j.get(key).and_then(Json::as_str);
    s.unwrap_or_else(|| panic!("no `{key}`")).to_string()
}

const ITEM: &str = "const LIMIT: i64 = 3;

struct Item { name: string, count: i64 }

fn make(name: string, count: i64) -> Item { Item { name, count } }

fn show(i: &Item) -> string { \"{i.name}={i.count}\" }

fn test_an_item_is_shown_with_its_count() { assert_eq(show(make(\"a\", 1)), \"a=1\"); }
";
const GET: &str = "fn get(x: i64) -> i64 { x * 2 }\n";
const PUT: &str = "fn put(x: i64) -> i64 { get(x) + 1 }\n";

#[test]
fn files_and_folders_beside_main_are_modules_of_one_program() {
    let main = "fn main() {
    let it: item::Item = item::make(\"q\", item::LIMIT);
    print(item::show(it), net::put(4));
}
";
    let files = [
        ("main.gft", main),
        ("item.gft", ITEM),
        ("net/get.gft", GET),
        ("net/put.gft", PUT),
    ];
    let folder = Folder::new("modules", &files);
    assert_eq!(folder.errors(), []);
    let ran = folder.graft(&["run", "."]);
    assert_eq!((stdout(&ran), stderr(&ran)), ("q=3 9\n".into(), "".into()));
    let formatted = folder.graft(&["fmt", ".", "--check"]);
    assert_eq!(formatted.status.code(), Some(0), "{}", stdout(&formatted));
    let tested = folder.reply(&["test", "."]);
    assert_eq!(tested.get("ok"), Some(&Json::Bool(true)));
    assert_eq!(tested.get("passed").and_then(Json::as_usize), Some(1));
}

#[test]
fn a_method_is_found_beside_the_type_of_its_value() {
    let main = "struct Own { n: i64 }

fn show(o: &Own) -> string { \"own {o.n}\" }

fn main() {
    let it = item::make(\"q\", 2);
    print(it.show(), Own { n: 1 }.show());
    for x in [item::make(\"r\", 3)] { print(x.show()); }
}
";
    let folder = Folder::new("methods", &[("main.gft", main), ("item.gft", ITEM)]);
    assert_eq!(folder.errors(), []);
    let ran = folder.graft(&["run", "."]);
    assert_eq!(stdout(&ran), "q=2 own 1\nr=3\n");

    let slip = main
        .replace("show", "describe")
        .replace("it.describe()", "it.descrbe()");
    let item = ITEM.replace("show", "describe");
    let main = main.replace("show", "describe");
    let folder = Folder::new("methods", &[("main.gft", &slip), ("item.gft", &item)]);
    folder.reply(&["fix", "."]);
    assert_eq!(folder.read("main.gft"), main);
}

#[test]
fn a_name_of_another_module_is_proposed_with_the_module() {
    let main = "fn main() uses io {
    let it = make(\"q\", LIMIT);
    print(show(it));
    print(web::load(1));
}
";
    let folder = Folder::new("names", &[("main.gft", main), ("item.gft", ITEM)]);
    let of = |name: &str| Some(format!("did you mean `item::{name}`?"));
    let unknown = |what: &str, name: &str| format!("unknown {what} `{name}`");
    let errors = folder.errors();
    let got: Vec<_> = errors[..3].iter().map(|e| (&e.1, &e.2)).collect();
    assert_eq!(
        got,
        [
            (&unknown("variable", "LIMIT"), &of("LIMIT")),
            (&unknown("function", "make"), &of("make")),
            (&unknown("function", "show"), &of("show")),
        ]
    );
    assert!(
        errors[3].1.contains("there is no module `web`") && errors[3].1.contains("`web.gft`"),
        "{}",
        errors[3].1
    );

    // All fixes at once, although one of them is inside the code of another.
    let fixed = folder.reply(&["fix", "."]);
    assert_eq!(
        fixed.get("fixed").and_then(Json::as_arr).map(<[_]>::len),
        Some(3)
    );
    assert_eq!(fixed.get("errors").and_then(Json::as_usize), Some(1));
    let main = folder.read("main.gft");
    assert!(
        main.contains("let it = item::make(\"q\", item::LIMIT);"),
        "{main}"
    );
    assert_eq!(folder.read("item.gft"), ITEM, "it had no error");
}

#[test]
fn an_effect_is_declared_all_the_way_up() {
    let mut src = "fn f0() { print(1); }\n".to_string();
    for i in 1..40 {
        src += &format!("\nfn f{i}() {{ f{}(); }}\n", i - 1);
    }
    src += "\nfn main() { f39(); }\n";
    let folder = Folder::new("effects", &[("main.gft", &src)]);
    let fixed = folder.graft(&["fix", "."]);
    assert_eq!(fixed.status.code(), Some(0), "{}", stderr(&fixed));
    let want = src
        .replace("() {", "() uses io {")
        .replace("main() uses io {", "main() {");
    assert_eq!(folder.read("main.gft"), want);
    assert_eq!(stdout(&folder.graft(&["run", "."])), "1\n");
}

#[test]
fn a_file_name_that_cannot_be_a_module_is_an_error() {
    let files = [("main.gft", "fn main() {}\n"), ("word-count.gft", GET)];
    let folder = Folder::new("wrong", &files);
    let error = text(&folder.reply(&["check", "."]), "error");
    assert!(error.contains("`word-count`"), "{error}");
    // By itself it is a program like any other.
    let alone = folder.reply(&["check", "word-count.gft"]);
    assert_eq!(alone.get("ok"), Some(&Json::Bool(true)));
}

#[test]
fn a_whole_folder_is_formatted_and_patched() {
    let files = [
        ("main.gft", "fn main() uses io { print(item::two()); }"),
        ("item.gft", "/// Two.\nfn two() -> i64 { 2 }\r\n"),
        ("done.gft", GET),
    ];
    let folder = Folder::new("format", &files);
    let names = |reply: &Json, key: &str| -> Vec<String> {
        let list = reply.get(key).and_then(Json::as_arr).expect("a list");
        let path = |p: &Json| p.as_str().expect("a path").replace('\\', "/");
        list.iter().map(path).collect()
    };
    let wrong = ["./item.gft", "./main.gft"];
    let checked = folder.reply(&["fmt", ".", "--check"]);
    assert_eq!(names(&checked, "changed"), wrong);
    let written = folder.reply(&["fmt", ".", "--write"]);
    assert_eq!(names(&written, "changed"), wrong);
    let checked = folder.reply(&["fmt", ".", "--check"]);
    assert_eq!(checked.get("ok"), Some(&Json::Bool(true)));
    let two = "// Two.\nfn two() -> i64 { 2 }\n";
    assert_eq!(folder.read("item.gft"), two);

    let tree = stdout(&folder.graft(&["tree", "."]));
    let hash = tree
        .lines()
        .find_map(|l| l.strip_prefix("item::two/body/0/value\tint\t2\t"))
        .map(str::trim_end)
        .expect("the node");
    let patch = format!(
        "[{{\"op\":\"replace\",\"at\":\"item::two/body/0/value\",\"expect_hash\":\"{hash}\",\"with\":\"2 + 2\"}}]"
    );
    std::fs::write(folder.0.join("patch.json"), patch).expect("write the patch");
    let patched = folder.reply(&["patch", ".", "patch.json"]);
    assert_eq!(names(&patched, "files"), ["./item.gft"]);
    assert_eq!(stdout(&folder.graft(&["run", "."])), "4\n");
    let again = folder.graft(&["patch", ".", "patch.json"]);
    assert_eq!(again.status.code(), Some(1));
    assert!(stderr(&again).contains("E0902"), "{}", stderr(&again));
}

#[test]
fn a_program_gets_its_arguments_and_input_and_ends_with_its_own_code() {
    let main = "fn main() -> result<unit, string> uses io {
    let given = args();
    let mut lines = 0;
    while true {
        match read_line() {
            some(line) => {
                lines += 1;
                print(\"{}: {}\", lines, line);
            }
            none => break,
        }
    }
    print(given);
    if len(given) > 2 {
        exit(7);
    }
    return err(\"too few\");
}
";
    let folder = Folder::new("input", &[("main.gft", main)]);
    let run = |args: &[&str]| {
        let mut all = vec!["run", "."];
        all.extend(args);
        let ran = graft(&folder.0, &all, "one\ntwo");
        (stdout(&ran), stderr(&ran), ran.status.code())
    };
    let lines = "1: one\n2: two\n";
    assert_eq!(
        run(&["--by", "a b", "", "việt \"q\""]),
        (
            format!("{lines}[\"--by\", \"a b\", \"\", \"việt \\\"q\\\"\"]\n"),
            String::new(),
            Some(7)
        )
    );
    assert_eq!(
        run(&[]),
        (
            format!("{lines}[]\n"),
            "Error: \"too few\"\n".into(),
            Some(1)
        )
    );
}

#[test]
fn the_environment_can_be_read_in_any_script() {
    let main = "fn main() uses io {
    print(env(\"GRAFT_TEST_NAME\"));
    print(env(\"GRAFT_TEST_NOTHING\"));
}
";
    let folder = Folder::new("env", &[("main.gft", main)]);
    let ran = Command::new(env!("CARGO_BIN_EXE_graft"))
        .args(["run", "."])
        .current_dir(&folder.0)
        .env("GRAFT_TEST_NAME", "Hà Nội 😀")
        .output()
        .expect("run graft");
    assert_eq!(stdout(&ran), "Some(\"Hà Nội 😀\")\nNone\n");
}

#[test]
fn a_failing_test_is_reported_and_the_others_still_run() {
    let src = "fn half(n: i64) -> result<i64, string> {
    if n % 2 == 1 {
        return err(format(\"{} is odd\", n));
    }
    return ok(n / 2);
}

fn test_even() -> result<unit, string> {
    assert_eq(half(4)?, 2);
    return ok();
}

fn test_odd() -> result<unit, string> {
    half(3)?;
    return ok();
}

fn test_wrong() {
    assert_eq(1 + 1, 3);
}
";
    let folder = Folder::new("tests", &[("half.gft", src)]);
    let ran = folder.graft(&["test", "half.gft", "--json"]);
    assert_eq!(ran.status.code(), Some(1));
    let reply = json::parse(stdout(&ran).trim()).expect("JSON");
    let count = |key: &str| reply.get(key).and_then(Json::as_usize);
    assert_eq!((count("passed"), count("failed")), (Some(1), Some(2)));
    let list = reply.get("failures").and_then(Json::as_arr);
    let list = list.expect("failures");
    let said = |i: usize| (text(&list[i], "name"), text(&list[i], "error"));
    assert_eq!(said(0), ("test_odd".into(), "error: 3 is odd".into()));
    assert!(said(1).1.contains("half.gft:19"), "{}", said(1).1);
    let one = folder.reply(&["test", "half.gft", "even"]);
    assert_eq!(one.get("ok"), Some(&Json::Bool(true)));
}

fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("samples")
}

#[test]
fn the_samples_are_canonical_and_pass_their_own_tests() {
    for (name, tests) in [("wordcount.gft", 1), ("json", 4), ("csv-report", 7)] {
        let reply = graft(&samples(), &["test", name, "--json"], "");
        let reply = json::parse(stdout(&reply).trim()).expect("JSON");
        assert_eq!(reply.get("ok"), Some(&Json::Bool(true)), "{name}");
        let passed = reply.get("passed").and_then(Json::as_usize);
        assert_eq!(passed, Some(tests), "{name}");
    }
    for entry in std::fs::read_dir(samples()).expect("samples") {
        let path = entry.expect("an entry").path();
        let path = path.to_str().expect("a plain name");
        let ran = graft(&samples(), &["fmt", path, "--check"], "");
        assert_eq!(ran.status.code(), Some(0), "{}", stdout(&ran));
    }
}

#[test]
fn the_word_count_agrees_with_counting_by_hand() {
    let input = "The cat, the dog\nand THE cat\n";
    let ran = graft(&samples(), &["run", "wordcount.gft"], input);
    let want = "       2        7       29  (input)
       3  the
       2  cat
       1  and
       1  dog
";
    assert_eq!((stdout(&ran), stderr(&ran)), (want.into(), "".into()));
}

#[test]
fn the_report_groups_a_table_and_says_what_is_wrong_with_it() {
    let sales = "city,sold,note\nHue,2,\"a, b\"\nHà Nội,10.5,x\nHue,4.25,\nHà Nội,1,z\n";
    let folder = Folder::new("report", &[("sales.csv", sales), ("bad.csv", "a,b\n1\n")]);
    let sample = samples().join("csv-report");
    let sample = sample.to_str().expect("a plain name");
    let run = |args: &[&str]| {
        let mut all = vec!["run", sample];
        all.extend(args);
        let ran = folder.graft(&all);
        (stdout(&ran), stderr(&ran), ran.status.code())
    };
    let want = "city    rows    sum  mean   low   high
------  ----  -----  ----  ----  -----
Hà Nội     2  11.50  5.75  1.00  10.50
Hue        2   6.25  3.12  2.00   4.25
total 17.75
";
    let whole = run(&["sales.csv", "--by", "city", "--sum", "sold"]);
    assert_eq!(whole, (want.into(), "".into(), Some(0)));
    let saved = run(&[
        "sales.csv",
        "--sum",
        "sold",
        "--by",
        "city",
        "--out",
        "r.txt",
    ]);
    assert_eq!(saved, ("wrote r.txt\n".into(), "".into(), Some(0)));
    assert_eq!(folder.read("r.txt"), want);
    for (args, error) in [
        (
            ["none.csv", "a", "b"],
            "Error: \"cannot read `none.csv`: no such file or folder\"\n",
        ),
        (
            ["bad.csv", "a", "b"],
            "Error: \"row 2 has 1 values, not 2\"\n",
        ),
        (
            ["sales.csv", "town", "sold"],
            "Error: \"there is no column `town`; there are city, sold, note\"\n",
        ),
    ] {
        let [file, by, sum] = args;
        let ran = run(&[file, "--by", by, "--sum", sum]);
        assert_eq!(ran, ("".into(), error.into(), Some(1)));
    }
}

#[test]
fn the_compiler_says_which_version_it_is() {
    let said = std::process::Command::new(env!("CARGO_BIN_EXE_graft"))
        .arg("--version")
        .output()
        .expect("runs");
    let want = format!("graft {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(String::from_utf8_lossy(&said.stdout), want);
    assert!(said.status.success());
}

/// `tests/shop` is a program in four files, written the way a Rust programmer writes one.
#[test]
fn a_project_written_like_one_of_rust_works_as_it_is() {
    let files = [
        (
            "graft.toml",
            "[package]\nname = \"shop\"\nversion = \"0.1.0\"\n",
        ),
        ("src/main.gft", include_str!("shop/main.gft")),
        ("src/model.gft", include_str!("shop/model.gft")),
        ("src/store.gft", include_str!("shop/store.gft")),
        ("src/report.gft", include_str!("shop/report.gft")),
    ];
    let folder = Folder::new("shop", &files);
    let shop = |release: bool, args: &[&str]| {
        let how: &[&str] = if release {
            &["run", "--release", "--"]
        } else {
            &["run", "--"]
        };
        let out = folder.graft(&[how, args].concat());
        (out.status.code(), stdout(&out) + &stderr(&out))
    };
    for (args, code, said) in [
        (&["add", "apple", "1.25", "10"][..], 0, ""),
        (&["add", "melon", "3", "2"], 0, ""),
        (&["sell", "apple", "4"], 0, "sold 4 x apple for 5.00\n"),
        (&["value"], 0, "13.50\n"),
        (&["sell", "kiwi", "1"], 1, "error: there is no kiwi\n"),
        (&["sell", "melon", "5"], 1, "error: only 2 melon, not 5\n"),
        (&["add", "x", "1.234", "1"], 1, "error: bad price 1.234\n"),
    ] {
        assert_eq!(
            shop(false, args),
            (Some(code), said.to_string()),
            "{args:?}"
        );
    }
    let table = "name     price  count\napple     1.25      6\nmelon     3.00      2\n";
    assert_eq!(shop(true, &["list"]), (Some(0), table.to_string()));
    let (code, said) = shop(false, &[]);
    assert!(code == Some(2) && said.starts_with("usage: shop"), "{said}");
    let tests = stdout(&folder.graft(&["test"]));
    assert!(tests.contains("1 passed, 0 failed"), "{tests}");
}

/// The file with the loop says nothing about a map, so it has to come from the other one.
#[test]
fn the_entries_of_a_map_of_another_module_are_counted() {
    let files = [
        (
            "main.gft",
            "mod stock;\n\nfn main() {\n    for (i, (name, count)) in stock::all().iter().enumerate() {\n        println!(\"{} {} {}\", i, name, count);\n    }\n    let s = stock::Stock::new();\n    for (i, entry) in s.by_size.iter().enumerate() {\n        println!(\"{} {:?} {}\", i, entry, entry.0);\n    }\n    for (i, x) in s.sizes().iter().enumerate() {\n        println!(\"{} {}\", i, x);\n    }\n}\n",
        ),
        (
            "stock.gft",
            "use std::collections::BTreeMap;\n\npub struct Stock {\n    pub by_size: BTreeMap<u32, (u32, u32)>,\n}\n\nimpl Stock {\n    pub fn new() -> Stock {\n        Stock { by_size: BTreeMap::from([(7, (1, 2)), (9, (3, 4))]) }\n    }\n\n    pub fn sizes(&self) -> Vec<u32> {\n        self.by_size.keys().cloned().collect()\n    }\n}\n\npub fn all() -> BTreeMap<String, u32> {\n    BTreeMap::from([(\"nut\".to_string(), 5), (\"bolt\".to_string(), 3)])\n}\n",
        ),
    ];
    let folder = Folder::new("counted-entries", &files);
    let said = "0 bolt 3\n1 nut 5\n0 (7, (1, 2)) 7\n1 (9, (3, 4)) 9\n0 7\n1 9\n";
    for how in [&["run", "."][..], &["run", "--release", "."]] {
        let out = folder.graft(how);
        assert_eq!(stdout(&out) + &stderr(&out), said);
    }
}

/// The same program under the names it would have in Rust. Its files are only read.
#[test]
fn a_project_in_rust_runs_as_it_is_and_is_never_written_to() {
    let main = include_str!("shop/main.gft").replace("store::{", "stock::store::{");
    let main = main
        .replace("mod store;", "mod stock;")
        .replace("use crate::stock", "use stock");
    let files = [
        (
            "Cargo.toml",
            "[package]\nname = \"shop\"\nversion = \"0.1.0\"\n",
        ),
        ("src/main.rs", main.as_str()),
        ("src/model.rs", include_str!("shop/model.gft")),
        ("src/report.rs", include_str!("shop/report.gft")),
        ("src/stock/mod.rs", "pub mod store;\n"),
        ("src/stock/store.rs", include_str!("shop/store.gft")),
        (
            "src/bin/other.rs",
            "fn main() { this is another program }\n",
        ),
    ];
    let folder = Folder::new("shop-in-rust", &files);
    let run = |args: &[&str]| {
        let out = folder.graft(&[&["run", "."], args].concat());
        (out.status.code(), stdout(&out) + &stderr(&out))
    };
    assert_eq!(
        run(&["add", "apple", "1.25", "10"]),
        (Some(0), String::new())
    );
    assert_eq!(run(&["value"]), (Some(0), "12.50\n".to_string()));
    let tests = stdout(&folder.graft(&["test", "."]));
    assert!(tests.contains("1 passed, 0 failed"), "{tests}");
    for command in [&["check", ".", "--fix"][..], &["fmt", ".", "--write"]] {
        let out = folder.graft(command);
        assert!(
            stderr(&out).contains("is a file of Rust"),
            "{}",
            stderr(&out)
        );
    }
    assert_eq!(folder.read("src/main.rs"), main);
}
