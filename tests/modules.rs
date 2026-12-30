//! Modules inside of a file, `mod name { .. }`, for everything that reads or writes a program:
//! the canonical text, errors, `graft test`, patches, and files that have such modules too.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use graft::check::check_project;
use graft::parser::{parse_file, parse_in};
use graft::patch::PatchOp;
use graft::printer::{print_file, print_items};
use graft::project::{module_of_path, Project, SourceFile};
use graft::serve::Session;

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

    fn graft(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_graft"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .expect("start graft")
    }

    fn says(&self, args: &[&str]) -> String {
        let out = self.graft(args);
        let said = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
        assert!(
            out.status.success(),
            "{args:?}: {said}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        said
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn canonical(src: &str) -> String {
    let parsed = parse_file(src, 0).unwrap_or_else(|e| panic!("{src}: {e:?}"));
    print_file(&parsed.items, &parsed.end_comments)
}

fn project_of(files: &[(&str, &str)]) -> Project {
    let mut project = Project {
        files: Vec::new(),
        items: Vec::new(),
    };
    for (k, (path, text)) in files.iter().enumerate() {
        let module = module_of_path(path).expect("a module");
        let parsed = parse_in(text, k as u32, &module).unwrap_or_else(|e| panic!("{e:?}"));
        project.items.extend(parsed.items);
        project.files.push(SourceFile {
            module,
            ..SourceFile::new(*path, *text)
        });
    }
    project
}

/// The errors of a program of one file, each with the line it is in.
fn errors(src: &str) -> Vec<(usize, String)> {
    let found = check_project(&project_of(&[("main.gft", src)]));
    let said = found
        .into_iter()
        .map(|d| (d.start.line, format!("{} {}", d.code, d.message)));
    said.collect()
}

#[test]
fn the_canonical_text_keeps_the_modules() {
    let src = "
use shapes::{double, Kind::*};
/// What there is.
pub mod shapes {
    use super::*;
    pub enum Kind { Round, Flat(i32) }
    pub fn double(x: i32) -> i32 { base() + inner::half(x) }
    pub mod inner { pub fn half(x: i32) -> i32 { super::super::base() + super::same(x) } pub fn same() {} }
    fn same(x: i32) -> i32 { x }
}
fn base() -> i32 { 1 }
fn same() -> i32 { 2 }
fn main() { let double = double(2); println!(\"{double} {}\", match Flat(3) { Round => 0, Flat(n) => n }); }
";
    let want = "mod shapes {
    // What there is.
    enum Kind { Round, Flat(i32) }

    fn double(x: i32) -> i32 { base() + inner::half(x) }

    mod inner {
        fn half(x: i32) -> i32 { base() + shapes::same(x) }

        fn same() {}
    }

    fn same(x: i32) -> i32 { x }
}

fn base() -> i32 { 1 }

fn same() -> i32 { 2 }

fn main() {
    let double = shapes::double(2);
    print(
        double,
        match shapes::Kind::Flat(3) {
            shapes::Kind::Round => 0,
            shapes::Kind::Flat(n) => n,
        },
    );
}
";
    let got = canonical(src);
    assert_eq!(got, want, "{got}");
    assert_eq!(canonical(&got), want);
}

/// `crate::` stands where the module, or one around it, has something of the same name.
#[test]
fn what_a_module_hides_is_named_from_the_root() {
    let src = "fn go() -> i32 { 1 }\nmod a { pub fn go() -> i32 { 2 } pub mod b { pub fn f() -> i32 { crate::go() * 10 + super::go() } } }\nfn main() { println!(\"{}\", a::b::f()); }\n";
    let got = canonical(src);
    assert!(got.contains("{ crate::go() * 10 + a::go() }"), "{got}");
    assert_eq!(canonical(&got), got);
}

/// What an `impl` in one module says about a type of another stands beside that type.
#[test]
fn functions_go_to_the_module_of_their_type() {
    let src = "mod a { pub struct S; }\nmod b { use super::a::S; fn one() -> i32 { 1 } impl S { pub fn n(&self) -> i32 { one() } } pub fn two() -> i32 { 2 } }\nfn main() { println!(\"{} {}\", a::S.n(), b::two()); }\n";
    let got = canonical(src);
    let want = "mod a {
    struct S;
}

mod b {
    fn one() -> i32 { 1 }
}

mod a {
    fn S::n(self: &S) -> i32 { b::one() }
}

mod b {
    fn two() -> i32 { 2 }
}

fn main() { print(a::S.n(), b::two()); }
";
    assert_eq!(got, want, "{got}");
    assert_eq!(canonical(&got), got);
}

#[test]
fn errors_name_things_as_the_program_does() {
    let cases = [
        (
            "mod shapes {\n    pub fn double(x: i32) -> i32 { x * 2 }\n}\nfn main() {\n    println!(\"{}\", shapes::tripel(1));\n}\n",
            5,
            "E0102 unknown function `shapes::tripel`",
        ),
        (
            "mod shapes {\n    pub struct Sq { pub side: f64 }\n}\nuse shapes::Sq;\nfn main() {\n    let s = Sq { sid: 1.0 };\n    println!(\"{}\", s.side);\n}\n",
            6,
            "E0512 struct `shapes::Sq` has no field `sid`; its fields are side",
        ),
        (
            "mod a {\n    pub fn f() -> i32 { 1 }\n    pub fn f() -> i32 { 2 }\n}\nfn main() { println!(\"{}\", a::f()); }\n",
            3,
            "E0103 function `a::f` is already defined",
        ),
        (
            "mod a { pub struct P { pub x: i32 } }\nmod b { pub struct P { pub x: i32 } pub fn show(p: &P) -> i32 { p.x } }\nfn main() {\n    println!(\"{}\", b::show(&a::P { x: 1 }));\n}\n",
            4,
            "E0201 argument: expected `&b::P`, found `a::P`",
        ),
        (
            "mod a {\n    pub fn f() -> i32 { super::nope() }\n}\nfn main() { println!(\"{}\", a::f()); }\n",
            2,
            "E0102 unknown function `nope`",
        ),
    ];
    for (src, line, message) in cases {
        let found = errors(src);
        assert!(
            found
                .iter()
                .any(|(l, m)| *l == line && m.starts_with(message)),
            "{src}: {found:?}"
        );
    }
}

#[test]
fn what_cannot_be_read_says_what_to_write() {
    for (src, message) in [
        (
            "mod a {\n    pub fn f() {}\n\nfn main() {}\n",
            "the module `a` is not closed; expected `}` before the end",
        ),
        (
            "use other::*;\nmod a { pub fn f() {} }\nfn main() { a::f(); }\n",
            "there is no `use ..::*` for what is in another file; write the names, or `module::name` where one is used",
        ),
        (
            "mod a { pub fn f() { let x = ; } }\nfn main() { a::f(); }\n",
            "expected an expression, found `;`",
        ),
    ] {
        let e = parse_file(src, 0).expect_err("it is refused");
        assert_eq!(e.msg, message, "{src}");
    }
}

/// The text of a session is the canonical one, so its errors have the lines of that.
#[test]
fn a_session_counts_the_lines_of_modules() {
    let src = "mod a { pub mod b { pub fn f() -> i32 { 1 } } pub fn g() -> i32 { \"x\" } }\nfn h() -> i32 { \"y\" }\nfn main() { println!(\"{} {} {}\", a::b::f(), a::g(), h()); }\n";
    let mut s = Session::from_sources(&[("main.gft", src)]).expect("it parses");
    let text = s.canonical_files().remove(0).1;
    let line_of = |what: &str| text.lines().position(|l| l.contains(what)).expect(what) + 1;
    let found: Vec<usize> = s.diagnostics().iter().map(|d| d.start.line).collect();
    assert_eq!(found, [line_of("\"x\""), line_of("\"y\"")], "{text}");
    for entry in s.outline() {
        let own = entry.name.rsplit("::").next().expect("a name");
        assert_eq!(entry.line, line_of(&format!("fn {own}(")), "{}", entry.name);
    }
}

fn insert(at: &str, with: &str) -> PatchOp {
    let with = with.replace('"', "\\\"");
    let json = format!("[{{\"op\":\"insert\",\"at\":\"{at}\",\"with\":\"{with}\"}}]");
    graft::patch::parse_patch(&json)
        .expect("a patch")
        .swap_remove(0)
}

#[test]
fn a_patch_can_add_to_a_module_of_a_file() {
    let src = "mod a { pub fn f() -> i32 { 1 } }\nfn main() { println!(\"{}\", a::f()); }\n";
    let mut s = Session::from_sources(&[("main.gft", src)]).expect("it parses");
    s.patch(&[insert("a::", "fn g() -> i32 { f() + 1 }")])
        .expect("it is added");
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    let text = s.canonical_files().remove(0).1;
    let want = "mod a {\n    fn f() -> i32 { 1 }\n\n    fn g() -> i32 { f() + 1 }\n}\n\nfn main() { print(\"{a::f()}\"); }\n";
    assert_eq!(text, want);
}

#[test]
fn tests_in_modules_are_run() {
    let main = "mod calc {
    pub fn sub(a: i32, b: i32) -> i32 { a - b }
    fn hidden() -> i32 { 5 }
    #[cfg(test)]
    mod tests {
        use super::*;
        fn helper() -> i32 { 1 }
        #[test]
        fn subtracts() { assert_eq!(sub(3, helper()), 2); }
        #[test]
        fn sees_what_is_hidden() { assert_eq!(super::hidden(), 5); }
    }
}
mod same {
    pub fn helper() -> i32 { 7 }
    #[cfg(test)]
    mod tests {
        fn helper() -> i32 { 8 }
        #[test]
        fn has_its_own() { assert_eq!(helper() + super::helper(), 15); }
    }
}
fn main() { println!(\"{} {}\", calc::sub(2, 1), same::helper()); }
";
    let folder = Folder::new("module-tests", &[("a.gft", main)]);
    let said = folder.says(&["test", "a.gft"]);
    for name in [
        "calc::test_subtracts",
        "calc::test_sees_what_is_hidden",
        "same::tests::test_has_its_own",
    ] {
        assert!(said.contains(&format!("ok     {name}")), "{said}");
    }
    assert!(said.contains("3 passed, 0 failed"), "{said}");
    assert_eq!(folder.says(&["run", "a.gft"]), "1 7\n");
}

/// Two files with modules inside, and one that is a module of a module.
#[test]
fn files_and_modules_inside_of_them_go_together() {
    let main = "mod geo;
use geo::{inner::deep, Sq};
mod local { use crate::geo; use super::geo::Sq; pub fn area(s: &Sq) -> f64 { geo::area(s) + super::base() as f64 } }
fn base() -> i32 { 1 }
fn main() { let s = Sq { side: 2.0 }; println!(\"{} {} {}\", geo::up(), deep(), local::area(&s)); }
";
    let geo = "pub mod far;
#[derive(Debug, Clone, Copy)]
pub struct Sq { pub side: f64 }
pub fn area(s: &Sq) -> f64 { s.side * s.side }
pub fn base() -> i32 { 2 }
pub fn up() -> i32 { super::base() * 10 + base() + self::base() * 100 + crate::base() * 1000 }
pub mod inner {
    use super::*;
    pub fn deep() -> i32 { base() + super::super::base() * 10 + helper() + far::own() }
    fn helper() -> i32 { 500 }
}
";
    // It sees what the module around it has before what the root has.
    let far = "use super::*;
use std::cmp::max;
pub fn own() -> i32 { base() * 1000 + max(3, 4) * 10000 + crate::base() * 100000 }
";
    let files = [
        ("src/main.rs", main),
        ("src/geo/mod.rs", geo),
        ("src/geo/far.rs", far),
    ];
    let folder = Folder::new("module-files", &files);
    assert_eq!(folder.says(&["run", "."]), "1212 142512 5\n");
}

/// `use shapes::*;` for a file, and names that one module passes on from another.
#[test]
fn a_use_can_go_through_other_files() {
    let main = "mod shapes;
mod util;
use shapes::prelude::*;
use shapes::{Circle, Kind};
use util::*;
fn main() {
    let c = Circle::new(2.0);
    println!(\"{:.2} {} {:?}\", c.area(), describe(&c), Kind::Round);
    println!(\"{} {} {}\", twice(3), shapes::size(&c), LIMIT);
    println!(\"{}\", match shapes::Kind::Flat(2) { Kind::Round => 0, Kind::Flat(n) => n });
    let twice = twice(4);
    println!(\"{twice} {}\", max(3, 4));
}
use std::cmp::max;
";
    let shapes = "pub mod circle;
mod kinds;
pub mod prelude { pub use super::describe; pub use super::Shape; }
pub use self::kinds::*;
pub use circle::size_of as size;
pub use circle::Circle;
pub trait Shape { fn area(&self) -> f64; }
pub fn describe(s: &impl Shape) -> String { format!(\"{:.1}\", s.area()) }
";
    let kinds = "#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind { Round, Flat(i32) }
use Kind::*;
pub fn usual() -> Kind { if true { Round } else { Flat(1) } }
";
    let circle = "use super::{usual, Kind, Shape};
#[derive(Debug, PartialEq)]
pub struct Circle { r: f64, kind: Kind }
impl Circle { pub fn new(r: f64) -> Self { Circle { r, kind: usual() } } }
impl Shape for Circle { fn area(&self) -> f64 { 3.0 * self.r * self.r } }
pub fn size_of(c: &Circle) -> f64 { if c.kind == Kind::Round { c.r } else { 0.0 } }
";
    let util = "pub const LIMIT: usize = 10;
pub fn twice(x: i32) -> i32 { x * 2 }
pub fn max(a: i32, b: i32) -> i32 { a + b + 1000 }
";
    let files = [
        ("src/main.rs", main),
        ("src/shapes/mod.rs", shapes),
        ("src/shapes/kinds.rs", kinds),
        ("src/shapes/circle.rs", circle),
        ("src/util.rs", util),
    ];
    let folder = Folder::new("module-passed-on", &files);
    let want = "12.00 12.0 Round\n6 2 10\n2\n8 4\n";
    assert_eq!(folder.says(&["run", "."]), want);
}

/// An operator that one file says about a type of another.
#[test]
fn an_operator_can_be_in_another_module_than_its_type() {
    let files = [
        (
            "src/main.rs",
            "mod a;\nmod b;\nfn main() { let mut s = a::V(1) + a::V(2); s += a::V(4); println!(\"{} {} {}\", s.0, (s * 3).0, (2 * a::V(5)).0); println!(\"{}\", a::V(9)[1]); }\n",
        ),
        ("src/a.rs", "#[derive(Clone, Copy)]\npub struct V(pub i32);\n"),
        (
            "src/b.rs",
            "use crate::a::V;\nuse std::ops::{Add, AddAssign, Index, Mul};\nimpl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0) } }\nimpl AddAssign for V { fn add_assign(&mut self, o: V) { self.0 += o.0; } }\nimpl Mul<i32> for V { type Output = V; fn mul(self, k: i32) -> V { V(self.0 * k) } }\nimpl Mul<V> for i32 { type Output = V; fn mul(self, v: V) -> V { V(self * v.0) } }\nimpl Index<usize> for V { type Output = i32; fn index(&self, _: usize) -> &i32 { &self.0 } }\n",
        ),
    ];
    let folder = Folder::new("module-operators", &files);
    assert_eq!(folder.says(&["run", "."]), "7 21 10\n9\n");
    // Several files can say what one does with a number, each for a type of its own.
    let of = |name: &str, by: i32| {
        format!("use std::ops::Mul;\n#[derive(Clone, Copy)]\npub struct {name}(pub f64);\nimpl Mul<{name}> for f64 {{ type Output = {name}; fn mul(self, v: {name}) -> {name} {{ {name}(self * v.0 * {by}.0) }} }}\nimpl Mul<f64> for {name} {{ type Output = {name}; fn mul(self, k: f64) -> {name} {{ k * self }} }}\n")
    };
    let (a, b) = (of("A", 1), of("B", 10));
    let files = [
        (
            "src/main.rs",
            "mod a;\nmod b;\nfn main() { println!(\"{} {} {} {}\", (2.0 * a::A(3.0)).0, (2.0 * b::B(3.0)).0, (a::A(1.5) * 2.0).0, 2.0 * 3.0); }\n",
        ),
        ("src/a.rs", a.as_str()),
        ("src/b.rs", b.as_str()),
    ];
    let folder = Folder::new("module-numbers", &files);
    assert_eq!(folder.says(&["run", "."]), "6 60 3 6\n");
}

/// Two traits can give a type functions of one name, and a call does not say here which it means.
#[test]
fn two_functions_of_one_name_for_a_type_are_refused() {
    let src = "mod a { pub trait Show { fn show(&self) -> String; } impl Show for i32 { fn show(&self) -> String { format!(\"a{}\", self) } } }\nmod b { pub trait Show { fn show(&self) -> String; } impl Show for i32 { fn show(&self) -> String { format!(\"b{}\", self) } } }\nfn main() { use a::Show; println!(\"{}\", 7.show()); }\n";
    let found = errors(src);
    let want = "E0103 `b::<i32 as Show>::show` is for the same type and has the same name, so a call of `show` would not say which one it means; give one of them another name";
    assert!(
        found.iter().any(|(line, m)| *line == 1 && m == want),
        "{found:?}"
    );
    let project = project_of(&[
        ("main.gft", "mod geo;\nmod b;\nfn main() { println!(\"{}\", geo::Sq.size()); }\n"),
        ("geo.gft", "pub struct Sq;\nimpl Sq { pub fn size(&self) -> i32 { 1 } }\n"),
        ("b.gft", "use crate::geo::Sq;\npub trait Sized2 { fn size(&self) -> i32; }\nimpl Sized2 for Sq { fn size(&self) -> i32 { 2 } }\n"),
    ]);
    let found = check_project(&project);
    assert!(found.iter().any(|d| d.code == "E0103"), "{found:?}");
}

/// Every program of `tests/rust` does the same inside of a module.
#[test]
fn a_whole_program_can_stand_in_a_module() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rust");
    let text_of = |src: &str| {
        let parsed = parse_file(src, 0).map_err(|e| format!("{e:?}\n{src}"))?;
        Ok::<_, String>(print_items(parsed.items.iter(), &parsed.end_comments, ""))
    };
    let mut count = 0;
    for entry in std::fs::read_dir(folder).expect("the folder is there") {
        let path = entry.expect("an entry").path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("it can be read");
        // A path from the root leads elsewhere then.
        if text.contains("crate::") {
            continue;
        }
        let inside = format!("mod inside {{\n{text}\n}}\n\nfn main() {{ inside::main(); }}\n");
        let once = text_of(&inside).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let twice = text_of(&once).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let plain = text_of(&text).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        // What changes by itself when it is read again is no matter of modules.
        if text_of(&plain).is_ok_and(|again| again == plain) {
            assert_eq!(once, twice, "{path:?}");
        }
        count += 1;
    }
    assert!(count > 400, "only {count} programs");
}
