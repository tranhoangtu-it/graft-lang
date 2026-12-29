//! Projects with a `graft.toml` and the packages they depend on, handled by the `graft`
//! command itself. The repositories are made here, so no network is used.

mod common;

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

/// A folder with its own cache of packages, which goes away with it.
struct World(PathBuf);

impl World {
    fn new(tag: &str) -> World {
        World(common::scratch_dir(&format!("packages-{tag}")))
    }

    fn put(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("make a folder");
        std::fs::write(path, text).expect("write a file");
    }

    fn read(&self, name: &str) -> String {
        let path = self.0.join(name);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    fn has(&self, name: &str) -> bool {
        self.0.join(name).exists()
    }

    fn command(&self, program: &str, folder: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(self.0.join(folder))
            .env("GRAFT_HOME", self.0.join("home"))
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn graft(&self, folder: &str, args: &[&str]) -> Output {
        let mut command = self.command(env!("CARGO_BIN_EXE_graft"), folder);
        command.args(args);
        command.output().expect("run graft")
    }

    /// Runs a command that has to work and gives what it printed.
    fn ok(&self, folder: &str, args: &[&str]) -> String {
        let out = self.graft(folder, args);
        assert!(
            out.status.success(),
            "graft {args:?} in {folder}: {}{}",
            text(&out.stdout),
            text(&out.stderr)
        );
        text(&out.stdout)
    }

    /// Runs a command that has to fail and gives everything it said.
    fn refused(&self, folder: &str, args: &[&str]) -> String {
        let out = self.graft(folder, args);
        let said = text(&out.stdout) + &text(&out.stderr);
        assert!(!out.status.success(), "graft {args:?} in {folder}: {said}");
        said
    }

    fn git(&self, folder: &str, args: &[&str]) -> String {
        let mut command = self.command("git", folder);
        command.args(["-c", "user.name=test", "-c", "user.email=test@localhost"]);
        command.args([
            "-c",
            "init.defaultBranch=main",
            "-c",
            "commit.gpgsign=false",
        ]);
        command.args(["-c", "tag.gpgsign=false", "-c", "core.autocrlf=false"]);
        let out = command.args(args).output().expect("run git");
        assert!(out.status.success(), "git {args:?}: {}", text(&out.stderr));
        text(&out.stdout).trim().to_string()
    }

    /// A package with these sources and dependencies.
    fn package(&self, folder: &str, name: &str, dependencies: &str, sources: &[(&str, &str)]) {
        let manifest = format!(
            "[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n\n[dependencies]\n{dependencies}"
        );
        self.put(&format!("{folder}/graft.toml"), &manifest);
        for (file, source) in sources {
            self.put(&format!("{folder}/src/{file}"), source);
        }
    }

    /// Makes a repository of the folder, or adds a commit to it, and tags that.
    fn commit(&self, folder: &str, tag: &str) -> String {
        if !self.has(&format!("{folder}/.git")) {
            self.git(folder, &["init", "--quiet"]);
        }
        self.git(folder, &["add", "-A"]);
        self.git(folder, &["commit", "--quiet", "--allow-empty", "-m", tag]);
        self.git(folder, &["tag", "-f", tag]);
        self.git(folder, &["rev-parse", "HEAD"])
    }

    /// `lib.gft` of this commit in the cache.
    fn cached(&self, commit: &str) -> PathBuf {
        let repositories = std::fs::read_dir(self.0.join("home/git")).expect("a cache");
        let checkouts = repositories.flatten().map(|r| r.path().join(commit));
        let mut found = checkouts
            .map(|c| c.join("src/lib.gft"))
            .filter(|f| f.is_file());
        found.next().expect("the commit in the cache")
    }
}
impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

fn says(said: &str, what: &str) {
    assert!(said.contains(what), "`{what}` is not in: {said}");
}

const SHAPES: &str = "\
const SIDES: i64 = 4;

struct Point { x: i64, y: i64 }

enum Shape { Dot, Square(i64) }

fn Point::sum(self: &Point) -> i64 { self.x + self.y }

fn _double(n: i64) -> i64 { n * 2 }

fn area(shape: &Shape) -> i64 {
    match shape {
        Shape::Dot => 0,
        Shape::Square(side) => max(side * side, 0),
    }
}

fn perimeter(side: i64) -> i64 { _double(_double(side)) }

fn at(list: &[i64], i: i64) -> i64 { list[i] }

fn test_of_the_package() { panic(\"is not run by who depends on it\"); }
";

/// A module of the package that reaches its root and another module.
const MORE: &str = "\
fn quad(side: i64) -> i64 { perimeter(side) + SIDES - deep::one() }

fn corner() -> Point { Point { x: 1, y: 2 } }
";

fn shapes(world: &World) {
    world.package(
        "shapes",
        "shapes",
        "",
        &[
            ("lib.gft", SHAPES),
            ("more.gft", MORE),
            ("deep/a.gft", "fn one() -> i64 { 1 }\n"),
            // Its own program is not part of who depends on it.
            ("main.gft", "fn main() { print(undefined()); }\n"),
        ],
    );
}

/// `max` of the program must not be what the package calls `max`.
const APP: &str = "\
use shapes::{Point, Shape};
use shapes::area;

fn max(a: i64, b: i64) -> i64 { a + b + 1000 }

fn main() {
    let p: Point = Point { x: 3, y: shapes::SIDES };
    let square = Shape::Square(shapes::more::quad(2));
    match square {
        Shape::Dot => print(\"dot\"),
        Shape::Square(side) => print(\"{side} {p.sum()} {area(square)} {max(1, 2)}\"),
    }
    print(shapes::more::corner().sum(), shapes::perimeter(1));
}

fn test_area() { assert_eq(area(Shape::Square(3)), 9); }
";

const APP_PRINTS: &str = "11 7 121 1003\n3 4\n";

#[test]
fn a_new_project_builds_runs_and_is_tested_from_any_folder() {
    let world = World::new("new");
    world.ok("", &["new", "hello"]);
    for file in ["graft.toml", "src/main.gft", ".gitignore", "AGENTS.md"] {
        assert!(world.has(&format!("hello/{file}")), "{file}");
    }
    says(&world.read("hello/AGENTS.md"), "graft guide");
    world.ok("hello", &["fmt", "--check"]);
    for folder in ["hello", "hello/src"] {
        assert_eq!(world.ok(folder, &["run"]), "Hello, world!\n");
        world.ok(folder, &["check"]);
        says(&world.ok(folder, &["test"]), "1 passed, 0 failed");
        says(&world.ok(folder, &["test", "greet"]), "test_greeting");
        world.ok(folder, &["build"]);
    }
    let program = if cfg!(windows) {
        "hello/hello.exe"
    } else {
        "hello/hello"
    };
    assert!(
        world.has(program),
        "the program is at the root of the project"
    );
    assert!(!world.has("hello/graft.lock"), "nothing to lock");
    // The folder and a file of it stand for the project as well.
    assert_eq!(world.ok("", &["run", "hello"]), "Hello, world!\n");
    assert_eq!(
        world.ok("", &["run", "hello/src/main.gft"]),
        "Hello, world!\n"
    );
    says(&world.refused("", &["new", "hello"]), "there already");
    // A path, whose last part need not be a name of the language.
    world.ok("", &["new", "hello/my-tool"]);
    assert!(world
        .ok("hello/my-tool", &["run"])
        .contains("Hello, world!"));
    says(&world.refused("hello", &["init"]), "already");

    world.ok("", &["new", "--lib", "helpers"]);
    assert!(world.has("helpers/src/lib.gft") && !world.has("helpers/src/main.gft"));
    world.ok("helpers", &["fmt", "--check"]);
    says(&world.ok("helpers", &["test"]), "1 passed, 0 failed");
    says(&world.refused("helpers", &["build"]), "no `fn main()`");

    std::fs::create_dir(world.0.join("made")).expect("a folder");
    world.ok("made", &["init"]);
    assert_eq!(world.ok("made", &["run"]), "Hello, world!\n");
    world.put("loose/main.gft", "fn main() {}\n");
    says(&world.refused("loose", &["init"]), "move the `.gft` files");
}

#[test]
fn a_path_dependency_is_part_of_the_program() {
    let world = World::new("path");
    shapes(&world);
    world.package("app", "app", "", &[("main.gft", APP)]);
    world.ok("app", &["add", "../shapes"]);
    says(
        &world.read("app/graft.toml"),
        "shapes = { path = \"../shapes\" }",
    );
    assert!(!world.has("app/graft.lock"), "folders are not locked");
    assert_eq!(world.ok("app", &["run"]), APP_PRINTS);
    assert_eq!(world.ok("app/src", &["run", "--fix"]), APP_PRINTS);
    world.ok("app", &["build", "--release"]);
    says(&world.ok("app", &["test"]), "1 passed, 0 failed");
    // A runtime error names the file by its package, wherever that lies.
    world.put(
        "app/src/main.gft",
        "fn main() { print(shapes::at([1], 5)); }\n",
    );
    let said = world.refused("app", &["run"]);
    says(&said, "at shapes/lib.gft:");
    assert!(!said.contains("packages-path"), "{said}");
    // `fmt` writes the names out, and only files of the project.
    world.put(
        "app/src/main.gft",
        "use shapes::area;\n\nfn main() { print(area(shapes::Shape::Dot)); }\n",
    );
    world.ok("app", &["fmt", "--write"]);
    assert_eq!(
        world.read("app/src/main.gft"),
        "fn main() { print(shapes::area(shapes::Shape::Dot)); }\n"
    );
    assert_eq!(world.read("shapes/src/lib.gft"), SHAPES);
    world.ok("app", &["remove", "shapes"]);
    assert!(!world.read("app/graft.toml").contains("shapes"));
    says(&world.refused("app", &["check"]), "shapes");
    says(
        &world.refused("app", &["remove", "shapes"]),
        "no dependency",
    );
}

#[test]
fn what_starts_with_an_underscore_stays_in_its_package() {
    let world = World::new("private");
    shapes(&world);
    let dependency = "shapes = { path = \"../shapes\" }\n";
    for body in [
        "print(shapes::_double(1));",
        "print(1.shapes::_double());",
        "let f: fn(i64) -> i64 = shapes::_double; print(f(1));",
    ] {
        let main = format!("fn main() {{ {body} }}\n");
        world.package("app", "app", dependency, &[("main.gft", &main)]);
        says(&world.refused("app", &["check"]), "_double");
    }
    // A package sees nothing of the program that depends on it.
    world.package(
        "peeks",
        "peeks",
        "",
        &[("lib.gft", "fn look() -> i64 { secret() + HIDDEN }\n")],
    );
    let main = "const HIDDEN: i64 = 1;\n\nfn secret() -> i64 { 7 }\n\nfn main() { print(peeks::look()); }\n";
    world.package(
        "app",
        "app",
        "peeks = { path = \"../peeks\" }\n",
        &[("main.gft", main)],
    );
    let said = world.refused("app", &["check"]);
    says(&said, "unknown function `secret`");
    says(&said, "HIDDEN");
}

#[test]
fn nothing_writes_into_a_package() {
    let world = World::new("write");
    // A missing `mut`, which is plain, and a missing `uses io`.
    let lib = "fn count() -> i64 { let n = 0; n += 1; n }\n";
    world.package("lib", "lib", "", &[("lib.gft", lib)]);
    let main = "fn main() { let n = lib::count(); n += 1; print(n); }\n";
    world.package(
        "app",
        "app",
        "lib = { path = \"../lib\" }\n",
        &[("main.gft", main)],
    );
    assert_eq!(world.ok("app", &["run"]), "2\n");
    world.ok("app", &["check"]);
    world.ok("app", &["build"]);
    assert_eq!(world.read("app/src/main.gft"), main);
    let said = world.graft("app", &["check", "--fix"]);
    says(&text(&said.stderr), "main.gft");
    says(&world.read("app/src/main.gft"), "let mut n");
    assert_eq!(world.read("lib/src/lib.gft"), lib);
    world.graft("app", &["fix"]);
    assert_eq!(world.read("lib/src/lib.gft"), lib);
    // Through the server too.
    let mut serve = world.command(env!("CARGO_BIN_EXE_graft"), "app");
    let mut serve = serve.arg("serve").spawn().expect("start graft serve");
    let asked = concat!(
        r#"{"cmd":"open","path":"."}"#,
        "\n",
        r#"{"cmd":"patch","patch":[{"op":"insert","at":"lib::","with":"fn more() {}"}]}"#,
        "\n",
        r#"{"cmd":"fix"}"#,
        "\n",
        r#"{"cmd":"save"}"#,
        "\n",
        r#"{"cmd":"run"}"#,
        "\n",
    );
    let mut input = serve.stdin.take().expect("its input");
    input.write_all(asked.as_bytes()).expect("asked");
    drop(input);
    let out = text(&serve.wait_with_output().expect("ends").stdout);
    let replies: Vec<&str> = out.lines().collect();
    says(replies[0], "\"ok\":true");
    says(replies[1], "part of a package");
    says(replies[3], "\"ok\":true");
    assert_eq!(world.read("lib/src/lib.gft"), lib);
}

#[test]
fn a_git_dependency_is_locked_until_an_update() {
    let world = World::new("git");
    shapes(&world);
    let first = world.commit("shapes", "v1.0.0");
    world.package("app", "app", "", &[("main.gft", APP)]);
    world.ok("app", &["add", "../shapes", "--tag", "v1.0.0"]);
    says(
        &world.read("app/graft.toml"),
        "shapes = { git = \"../shapes\", tag = \"v1.0.0\" }",
    );
    says(&world.read("app/graft.lock"), &first);
    assert_eq!(world.ok("app", &["run"]), APP_PRINTS);
    // The tag moves and the folder changes; what is locked stays.
    world.put("shapes/src/lib.gft", &SHAPES.replace("= 4;", "= 5;"));
    let second = world.commit("shapes", "v1.0.0");
    let lock = world.read("app/graft.lock");
    assert_eq!(world.ok("app", &["run"]), APP_PRINTS);
    assert_eq!(world.read("app/graft.lock"), lock);
    // Also with an empty cache, which is filled with the locked commit.
    std::fs::remove_dir_all(world.0.join("home")).expect("empty the cache");
    assert_eq!(world.ok("app", &["run"]), APP_PRINTS);
    world.ok("app", &["update"]);
    says(&world.read("app/graft.lock"), &second);
    assert_eq!(world.ok("app", &["run"]), "12 8 144 1003\n3 4\n");

    // What was changed in the cache is not built.
    let cached = world.cached(&second);
    let good = std::fs::read_to_string(&cached).expect("read the cache");
    std::fs::write(&cached, good.replace("= 5;", "= 6;")).expect("change the cache");
    says(&world.refused("app", &["run"]), "has the hash of");
    std::fs::write(&cached, &good).expect("put it back");
    assert_eq!(world.ok("app", &["run"]), "12 8 144 1003\n3 4\n");
    // Neither is another content under the same commit.
    let lock = world.read("app/graft.lock");
    let at = lock.find("hash = \"").expect("a hash") + 8;
    let mut wrong = lock.clone();
    wrong.replace_range(at..at + 8, "00000000");
    world.put("app/graft.lock", &wrong);
    says(&world.refused("app", &["build"]), "has the hash of");

    // A branch and a commit.
    world.put("app/graft.lock", &lock);
    world.ok("app", &["add", "../shapes", "--rev", &first]);
    says(&world.read("app/graft.lock"), &first);
    assert_eq!(world.ok("app", &["run"]), APP_PRINTS);
    world.ok("app", &["add", "../shapes", "--branch", "main"]);
    says(&world.read("app/graft.lock"), &second);
    let before = world.read("app/graft.toml");
    says(
        &world.refused("app", &["add", "../shapes", "--tag", "v9"]),
        "no tag `v9`",
    );
    assert_eq!(world.read("app/graft.toml"), before);
}

#[test]
fn two_ways_to_a_third_package() {
    let world = World::new("diamond");
    world.package("base", "base", "", &[("lib.gft", "fn n() -> i64 { 1 }\n")]);
    world.commit("base", "v1");
    let at_v1 = "base = { git = \"../base\", tag = \"v1\" }\n";
    let left = "fn n() -> i64 { base::n() + 1 }\n";
    let right = "fn n() -> i64 { base::n() + 2 }\n";
    world.package("left", "left", at_v1, &[("lib.gft", left)]);
    world.package("right", "right", at_v1, &[("lib.gft", right)]);
    let both = "left = { path = \"../left\" }\nright = { path = \"../right\" }\n";
    let main = "fn main() { print(left::n() + right::n()); }\n";
    world.package("app", "app", both, &[("main.gft", main)]);
    assert_eq!(world.ok("app", &["run"]), "5\n");

    // Another name for the same commit is the same package.
    world.git("base", &["tag", "also"]);
    let also = "base = { git = \"../base\", tag = \"also\" }\n";
    world.package("right", "right", also, &[("lib.gft", right)]);
    assert_eq!(world.ok("app", &["run"]), "5\n");

    world.put("base/src/lib.gft", "fn n() -> i64 { 10 }\n");
    world.commit("base", "v2");
    let at_v2 = "base = { git = \"../base\", tag = \"v2\" }\n";
    world.package("right", "right", at_v2, &[("lib.gft", right)]);
    let said = world.refused("app", &["run"]);
    says(&said, "two packages are called `base`");
    says(&said, "tag = \"v2\"");
}

#[test]
fn circles_and_clashes_are_errors() {
    let world = World::new("clash");
    let lib = [("lib.gft", "fn n() -> i64 { 1 }\n")];
    world.package("a", "a", "b = { path = \"../b\" }\n", &lib);
    world.package("b", "b", "a = { path = \"../a\" }\n", &lib);
    let main = "fn main() {}\n";
    let on_a = "a = { path = \"../a\" }\n";
    world.package("app", "app", on_a, &[("main.gft", main)]);
    says(&world.refused("app", &["check"]), "app -> a -> b -> a");
    says(&world.refused("a", &["check"]), "a -> b -> a");

    world.package("a", "a", "", &lib);
    world.put("app/src/a.gft", "fn m() {}\n");
    says(
        &world.refused("app", &["check"]),
        "there is a package of that name",
    );
    std::fs::remove_file(world.0.join("app/src/a.gft")).expect("removed");

    world.package(
        "app",
        "app",
        "c = { path = \"../a\" }\n",
        &[("main.gft", main)],
    );
    says(&world.refused("app", &["check"]), "is called `a`");
    world.package(
        "app",
        "app",
        "gone = { path = \"../gone\" }\n",
        &[("main.gft", main)],
    );
    says(
        &world.refused("app", &["check"]),
        "graft.toml:6: dependency `gone`",
    );
    world.package("empty", "empty", "", &[("main.gft", main)]);
    world.package(
        "app",
        "app",
        "empty = { path = \"../empty\" }\n",
        &[("main.gft", main)],
    );
    says(&world.refused("app", &["check"]), "src/lib.gft");
}

#[test]
fn hostile_names_and_addresses_are_refused() {
    let world = World::new("hostile");
    for name in ["-x", "a b", "std", "A", "x/y", "x/.."] {
        world.refused("", &["new", name]);
    }
    assert!(!world.has("x") && !world.has("a b"));
    world.ok("", &["new", "app"]);
    for source in [
        "-x",
        "ext::sh -c echo",
        "http://localhost/x",
        "git://localhost/x",
        "ssh://-oProxyCommand=x/y",
        "-oProxyCommand=x@host:y",
        "host:-x",
    ] {
        let manifest = format!(
            "[package]\nname = \"app\"\nversion = \"1\"\n[dependencies]\nx = {{ git = \"{source}\" }}\n"
        );
        world.put("app/graft.toml", &manifest);
        let said = world.refused("app", &["check"]);
        // `host:-x` names a path on a host, which is left to `ssh`.
        if source != "host:-x" {
            says(&said, "is not fetched");
        }
    }
    world.ok("app", &["new", "other"]);
    let manifest = "[package]\nname = \"app\"\nversion = \"1\"\n[dependencies]\n";
    world.put("app/graft.toml", manifest);
    for args in [
        &["add", "-x"][..],
        &["add", "ext::sh -c echo"],
        &["add", "../nowhere"],
        &["add", ".", "--tag", "-x"],
        &["add", ".", "--rev", "--upload-pack=x"],
    ] {
        world.refused("app", args);
    }
    assert_eq!(world.read("app/graft.toml"), manifest);

    // A repository cannot reach for folders around it.
    world.package("outside", "outside", "", &[("lib.gft", "fn n() {}\n")]);
    world.package(
        "sneaky",
        "sneaky",
        "outside = { path = \"../../../../outside\" }\n",
        &[("lib.gft", "fn n() {}\n")],
    );
    world.commit("sneaky", "v1");
    says(
        &world.refused("app", &["add", "../sneaky", "--tag", "v1"]),
        "outside",
    );
    assert_eq!(world.read("app/graft.toml"), manifest);
}

#[test]
fn mistakes_in_the_manifest_name_their_line() {
    let world = World::new("toml");
    world.ok("", &["new", "app"]);
    let head = "[package]\nname = \"app\"\nversion = \"1\"\n\n[dependencies]\n";
    for (wrong, what) in [
        ("x = \"1.0\"", "graft.toml:6: `x` is written"),
        ("x = { path = 'a' ", "graft.toml:6: `,` or `}`"),
        ("x = { pat = \"a\" }", "graft.toml:6: unknown key `pat`"),
        (
            "[dependencies]",
            "graft.toml:6: `[dependencies]` stands twice",
        ),
        ("[features]", "graft.toml:6: unknown section"),
    ] {
        world.put("app/graft.toml", &format!("{head}{wrong}\n"));
        says(&world.refused("app", &["build"]), what);
    }
    world.put("app/graft.toml", "[package]\nname = \"app\"\n");
    says(&world.refused("app", &["build"]), "needs a `version`");
    world.put("app/graft.toml", head);
    world.put("app/graft.lock", "nonsense\n");
    says(&world.refused("app", &["build"]), "graft.lock:1:");
}

#[test]
fn without_git_it_says_so() {
    let world = World::new("nogit");
    world.ok("", &["new", "app"]);
    world.put(
        "app/graft.toml",
        "[package]\nname = \"app\"\nversion = \"1\"\n[dependencies]\nx = { git = \"https://localhost/x\" }\n",
    );
    std::fs::create_dir(world.0.join("nothing")).expect("a folder");
    let mut command = world.command(env!("CARGO_BIN_EXE_graft"), "app");
    command.env("PATH", world.0.join("nothing")).arg("check");
    let out = command.output().expect("run graft");
    assert!(!out.status.success());
    says(&text(&out.stderr), "cannot run `git`");
}
