//! What a person sees of the macros of a program: where an error is, what becomes of the file,
//! and what is refused. That they print what they print in Rust is for `tests/rust`.

mod common;

use std::path::PathBuf;
use std::process::Command;

struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str, files: &[(&str, &str)]) -> Folder {
        let folder = Folder(common::scratch_dir(tag));
        for (name, text) in files {
            let path = folder.0.join(name);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("make a folder");
            std::fs::write(path, text).expect("write a file");
        }
        folder
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).expect("read a file")
    }

    /// What a command prints, both what it answers and what it says beside that.
    fn graft(&self, args: &[&str]) -> (String, String) {
        let done = Command::new(env!("CARGO_BIN_EXE_graft"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .expect("graft runs");
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("\r\n", "\n");
        (text(&done.stdout), text(&done.stderr))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The first error of a program, and its line and column.
fn first_error(tag: &str, text: &str) -> (String, String) {
    let folder = Folder::new(tag, &[("a.gft", text)]);
    let said = folder.graft(&["check", "a.gft"]).1;
    let mut lines = said.lines();
    let error = lines.next().unwrap_or_default().to_string();
    let place = lines.next().unwrap_or_default();
    let place = place.rsplit_once("a.gft:").map_or("", |(_, at)| at);
    (error, place.to_string())
}

#[test]
fn an_error_points_to_the_call_or_the_argument_and_names_the_macro() {
    const ADD: &str = "macro_rules! add {\n    ($a:expr, $b:expr) => { $a + $b };\n}\n";
    const SHOW: &str =
        "macro_rules! show {\n    ($a:expr) => { println!(\"{}\", $a + missing) };\n}\n";
    let cases = [
        // The argument is what is wrong.
        (
            format!("{ADD}fn main() {{\n    println!(\"{{}}\", add!(1, zz));\n}}\n"),
            "error[E0101]: unknown variable `zz`; this is in what `add!` stands for",
            "5:28",
        ),
        // The macro says it itself.
        (
            format!("{SHOW}fn main() {{\n    let a = 1;\n    show!(a);\n}}\n"),
            "error[E0101]: unknown variable `missing`; this is in what `show!` stands for",
            "6:5",
        ),
        // What it makes is no statement.
        (
            "macro_rules! m { ($a:expr) => { let y = ; }; }\nfn main() {\n    m!(3);\n}\n"
                .to_string(),
            "error[E0002]: expected an expression, found `;`; this is in what `m!` stands for",
            "3:5",
        ),
        // Behind a call everything is where it is in the file.
        (
            format!("{ADD}fn main() {{\n    let x = add!(1, 2); let y = nope;\n}}\n"),
            "error[E0101]: unknown variable `nope`",
            "5:33",
        ),
    ];
    for (i, (text, error, place)) in cases.iter().enumerate() {
        let found = first_error(&format!("macro-error{i}"), text);
        assert_eq!(
            (found.0.as_str(), found.1.as_str()),
            (*error, *place),
            "{text}"
        );
    }
}

#[test]
fn a_call_or_a_rule_that_does_not_fit_says_so() {
    let cases = [
        (
            "macro_rules! add { ($a:expr, $b:expr) => { $a + $b }; }\nfn main() { println!(\"{}\", add!(1)); }\n",
            "error[E0002]: the rule of `add!` does not fit `1`",
        ),
        (
            "macro_rules! k { (up) => { 1 }; (down) => { 2 }; }\nfn main() { println!(\"{}\", k!(left right)); }\n",
            "error[E0002]: none of the 2 rules of `k!` fits `left right`",
        ),
        (
            "macro_rules! m { ($($t:tt)*) => { m!(x $($t)*) }; }\nfn main() { m!(a); }\n",
            "error[E0006]: macros call each other more than 200 deep here, the last one is `m!`; Rust stops at 128",
        ),
        (
            "macro_rules! m { ($($t:tt)*) => { m!($($t)* $($t)* a) }; }\nfn main() { m!(a); }\n",
            "error[E0002]: `m!` stands for more text than fits here",
        ),
        (
            "macro_rules! m { ($x:expression) => { $x }; }\nfn main() {}\n",
            "error[E0002]: `expression` is no kind of fragment; there are ident, expr, ty, tt, literal, pat, stmt, block, path, lifetime, vis, item and meta",
        ),
        (
            "macro_rules! m { ($k:ident) => { compile_error!(\"only up is a key\") }; }\nfn main() { m!(a); }\n",
            "error[E0002]: only up is a key",
        ),
        (
            "fn main() { println!(\"{}\", nobody!(3)); }\n",
            "error[E0002]: `nobody!` is not known; write the function call without the `!`",
        ),
    ];
    for (i, (text, error)) in cases.iter().enumerate() {
        assert_eq!(
            first_error(&format!("macro-rule{i}"), text).0,
            *error,
            "{text}"
        );
    }
}

/// A name in a macro that is no argument and no variable of its own is what bears the name where
/// the macro is written. Written out it would be another one here.
#[test]
fn a_name_that_would_mean_something_else_at_the_call_is_refused() {
    let hidden = [
        "macro_rules! m { () => { helper(2) }; }\nfn helper(x: i32) -> i32 { x * 3 }\nfn main() { let helper = 5; println!(\"{} {}\", helper, m!()); }\n",
        "fn main() { let x = 1; macro_rules! get { () => { x }; } let x = 2; println!(\"{} {}\", x, get!()); }\n",
        "fn main() { let x = 1; macro_rules! get { ($e:expr) => { $e + x }; } for x in 5..7 { println!(\"{}\", get!(x)); } }\n",
        // The other one is declared by a call.
        "macro_rules! set { ($n:ident, $e:expr) => { let $n = $e; }; }\nfn main() { let x = 1; macro_rules! get { () => { x }; } set!(x, 2); println!(\"{} {}\", x, get!()); }\n",
        "fn main() { let x = 1; macro_rules! with { ($n:ident) => { { let $n = 9; $n + x } }; } println!(\"{}\", with!(x)); }\n",
    ];
    for (i, text) in hidden.iter().enumerate() {
        let error = first_error(&format!("macro-hidden{i}"), text).0;
        assert!(
            error.contains("hides it where it is called"),
            "{text}\n{error}"
        );
    }
}

#[test]
fn the_line_of_an_error_at_run_time_is_that_of_the_call() {
    let text = "macro_rules! at {\n    ($v:expr) => { $v[7] };\n}\nfn main() {\n    let v = vec![1, 2];\n    println!(\"{}\", at!(v));\n}\n";
    let folder = Folder::new("macro-line", &[("a.gft", text)]);
    let said = folder.graft(&["run", "a.gft"]).1;
    assert!(said.contains("at a.gft:6 in main"), "{said}");
}

const COUNTED: &str = "\
// The program counts.

/// Counts what it gets.
macro_rules! count {
    () => { 0 };
    ($head:tt $($tail:tt)*) => { 1 + count!($($tail)*) };
}

// The first thing that runs.
fn main() {
    let mut words = 0;
    words += count!(a b c); // three
    println!(\"{words}\");
}
";

/// A macro is no part of Graft, so the canonical text has what it stands for.
#[test]
fn the_canonical_text_has_what_a_macro_stands_for() {
    let folder = Folder::new("macro-fmt", &[("a.gft", COUNTED)]);
    let (_, said) = folder.graft(&["fmt", "--write", "a.gft"]);
    assert_eq!(
        said,
        "note: Graft has no macros of its own, so what `count!` stood for is written out in their place\n"
    );
    let text = folder.read("a.gft");
    assert!(text.starts_with("// The program counts.\n"), "{text}");
    assert!(
        text.contains("// The first thing that runs.\nfn main()"),
        "{text}"
    );
    assert!(
        !text.contains("macro_rules!") && !text.contains("Counts what it gets"),
        "{text}"
    );
    assert!(text.contains("// three"), "{text}");
    let (listed, said) = folder.graft(&["fmt", "--check", "a.gft"]);
    assert_eq!((listed.as_str(), said.as_str()), ("", ""));
    assert_eq!(folder.graft(&["run", "a.gft"]).0, "3\n");
}

/// `--fix` writes the macros out only when it writes the file, and says so once.
#[test]
fn a_fix_says_once_that_the_macros_are_written_out() {
    let text = "macro_rules! twice { ($e:expr) => { $e * 2 }; }\nfn main() {\n    let n = 1;\n    n += twice!(3);\n    print(twice!(n));\n}\n";
    let folder = Folder::new("macro-fix", &[("a.gft", text)]);
    let (_, said) = folder.graft(&["check", "--fix", "a.gft"]);
    assert_eq!(
        said.matches("note: Graft has no macros").count(),
        1,
        "{said}"
    );
    assert!(!folder.read("a.gft").contains("twice"));
    assert_eq!(folder.graft(&["run", "a.gft"]).0, "14\n");

    // Nothing to put right: the file stays as it is.
    let right = text.replace("let n", "let mut n");
    let folder = Folder::new("macro-kept", &[("a.gft", &right)]);
    let (_, said) = folder.graft(&["check", "--fix", "a.gft"]);
    assert_eq!((said.as_str(), folder.read("a.gft")), ("", right));
}

#[test]
fn a_macro_of_one_file_can_be_called_in_the_others() {
    let main = "#[macro_use]\nmod tools;\nmod shapes;\nfn main() {\n    println!(\"{}\", square!(3 + 1));\n    println!(\"{}\", shapes::area(2));\n}\n";
    let tools = "#[macro_export]\nmacro_rules! square {\n    ($x:expr) => { $x * $x };\n}\n";
    let shapes = "use crate::square;\npub fn area(r: i64) -> i64 { square!(r) * 3 }\n";
    let folder = Folder::new(
        "macro-files",
        &[
            ("main.rs", main),
            ("tools.rs", tools),
            ("shapes.rs", shapes),
        ],
    );
    assert_eq!(
        folder.graft(&["run", "."]),
        ("16\n12\n".to_string(), String::new())
    );
}
