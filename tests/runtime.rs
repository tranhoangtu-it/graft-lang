//! What a program does when the system refuses something: an output nobody reads, an input
//! that cannot be read, paths of all kinds. And what holds for every run of its own.

mod common;

use std::path::PathBuf;
use std::process::{Command, Stdio};

use common::{compile_for, linux, run_everywhere, scratch_dir};
use graft::link::{write_executable, Os};

/// The program as an executable of this system in a folder of its own.
fn built(tag: &str, src: &str) -> (PathBuf, PathBuf) {
    let dir = scratch_dir(tag);
    let mut exe = dir.join("program");
    exe.set_extension(Os::host().exe_extension());
    let image = compile_for(Os::host(), src).unwrap_or_else(|d| panic!("{}", d[0].to_human()));
    write_executable(&exe, &image, Os::host()).expect("write the program");
    (dir, exe)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

#[test]
fn a_message_of_any_length_goes_to_the_errors() {
    let src = "fn main() uses io { print(\"before\"); panic(repeat(\"x\", 200000)); }";
    for ran in run_everywhere("long-message", src, "") {
        assert_eq!((ran.out.as_str(), ran.code), ("before\n", 101));
        let whole = format!("error: {}\n  at test.gft:1 in main\n", "x".repeat(200_000));
        assert_eq!(ran.err, whole);
    }
}

#[test]
fn a_program_ends_when_nobody_reads_what_it_prints() {
    let src = "fn main() uses io { loop { print(\"on and on\"); } }";
    let (dir, exe) = built("unread", src);
    let mut command = Command::new(&exe);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = graft::runner::start(&mut command).expect("runs");
    drop(child.stdout.take());
    let done = child.wait_with_output().expect("ends");
    assert_eq!(text(&done.stderr), "");
    // On Linux the system may end it with a signal.
    assert!(
        matches!(done.status.code(), Some(1) | None),
        "{:?}",
        done.status
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(target_os = "linux")]
#[test]
fn a_program_says_that_the_disk_is_full() {
    let (dir, exe) = built("full", "fn main() uses io { print(\"lost\"); }");
    let full = std::fs::File::create("/dev/full").expect("there is one");
    let mut command = Command::new(&exe);
    command.stdout(full).stderr(Stdio::piped());
    let child = graft::runner::start(&mut command).expect("runs");
    let done = child.wait_with_output().expect("ends");
    let why = "error: cannot write the output: the disk is full\n";
    assert_eq!(
        (text(&done.stderr).as_str(), done.status.code()),
        (why, Some(1))
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(windows)]
#[test]
fn an_input_that_cannot_be_read_is_no_empty_input() {
    let (dir, exe) = built(
        "unreadable",
        "fn main() uses io { print(len(read_input())); }",
    );
    let only_written = std::fs::File::create(dir.join("input")).expect("a file");
    let done = Command::new(&exe)
        .stdin(only_written)
        .output()
        .expect("runs");
    let why = "error: cannot read the input: permission denied\n";
    assert_eq!(
        (text(&done.stderr).as_str(), done.status.code()),
        (why, Some(1))
    );
    let nothing = Command::new(&exe)
        .stdin(Stdio::null())
        .output()
        .expect("runs");
    assert_eq!(
        (text(&nothing.stdout).as_str(), nothing.status.code()),
        ("0\n", Some(0))
    );
    let _ = std::fs::remove_dir_all(dir);
}

const PATHS: &str = "fn as_text<T>(r: result<T, io::Error>) -> result<T, string> {
    ok(r?)
}

fn told<T>(r: result<T, io::Error>) -> string {
    return match as_text(r) { ok(_) => \"fine\", err(why) => why };
}

fn main() uses io {
    let part = repeat(\"long\", 30);
    let mut path = clone(part);
    print(told(create_dir(path)));
    for i in 0..4 {
        path = path + \"/\" + part;
        print(told(create_dir(path)));
    }
    let file = path + \"/file.txt\";
    print(told(write_file(file, \"inside\")));
    print(\"{} {} {}\", read_file(file), exists(file), list_dir(path));
    print(told(remove_file(file)));
    print(told(write_file(repeat(\"x\", 300), \"\")));
    print(told(read_file(part)));
    print(told(list_dir(\"\")));
    print(told(read_file(\"a\\0b\")));
    print(exists(\"\"));
}
";

#[test]
fn paths_can_be_long_and_what_is_wrong_with_one_is_said() {
    let (dir, exe) = built("paths", PATHS);
    let mut command = Command::new(&exe);
    command
        .current_dir(&dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = graft::runner::start(&mut command).expect("runs");
    let done = child.wait_with_output().expect("ends");
    let name = "x".repeat(300);
    let part = "long".repeat(30);
    let long = match cfg!(windows) {
        true => "no such file or folder",
        false => "the path is too long",
    };
    let want = format!(
        "fine\nfine\nfine\nfine\nfine\nfine\nOk(\"inside\") true Ok([\"file.txt\"])\nfine\n\
         cannot write `{name}`: {long}\ncannot read `{part}`: it is a folder\n\
         cannot list ``: no such file or folder\n\
         cannot read `a\0b`: a path has no zero byte in it\nfalse\n"
    );
    assert_eq!(
        (text(&done.stdout), text(&done.stderr)),
        (want, String::new())
    );
    // The standard library needs the long form of the path to clean up.
    let whole = std::fs::canonicalize(&dir).expect("the folder");
    std::fs::remove_dir_all(whole).expect("removed");
}

#[test]
fn equal_values_hash_alike_in_one_run_and_not_in_the_next() {
    let src = "struct P { x: f64, s: string }\n\
        fn main() uses io {\n\
            let p = P { x: 0.0, s: \"a\" + \"b\" };\n\
            print(hash(p) == hash(P { x: -0.0, s: \"ab\" }));\n\
            print(hash(\"key\"));\n\
        }\n";
    let mut seen = std::collections::HashSet::new();
    let all = run_everywhere("hash", src, "");
    let count = all.len();
    for ran in all {
        let (same, number) = ran.out.split_once('\n').expect("two lines");
        assert_eq!(same, "true");
        seen.insert(number.to_string());
    }
    assert_eq!(seen.len(), count, "{seen:?}");
}

/// Keys that differ only in their highest bits must not all start from one place.
#[test]
fn a_map_is_fast_for_keys_that_differ_little() {
    let src = "fn main() uses io {\n\
            let start = now_ms();\n\
            let mut by_number: map<f64, i64> = new_map();\n\
            let mut by_bits: map<i64, i64> = new_map();\n\
            for i in 0..60000 {\n\
                by_number[to_f64(i) * 1024.0] = i;\n\
                by_bits[i << 44] = i;\n\
            }\n\
            let mut sum = 0;\n\
            for i in 0..60000 { sum += by_number[to_f64(i) * 1024.0] - by_bits[i << 44]; }\n\
            print(\"{} {} {}\", len(by_number), len(by_bits), sum);\n\
            print(now_ms() - start < 5000);\n\
        }\n";
    for ran in run_everywhere("near-keys", src, "") {
        assert_eq!(ran.out, "60000 60000 0\ntrue\n", "{}", ran.err);
    }
}

/// Memory that small blocks of one size had serves blocks of another one.
#[test]
fn freed_memory_is_used_for_blocks_of_any_size() {
    if !linux::available() {
        eprintln!("skipped: no Linux shell");
        return;
    }
    let src = "fn pages() -> i64 uses io {\n\
            return unwrap(parse_i64(words(unwrap(read_file(\"/proc/self/statm\")))[1]));\n\
        }\n\
        fn fill(size: i64, total: i64) -> i64 uses io {\n\
            let mut all: vec<string> = [];\n\
            for i in 0..total / size { all.push(repeat(\"x\", size)); }\n\
            return pages();\n\
        }\n\
        fn main() uses io {\n\
            let first = fill(40, 32000000);\n\
            let mut most = first;\n\
            for size in [100, 1000, 10000, 60000, 300000, 24] {\n\
                most = max(most, fill(size, 16000000));\n\
            }\n\
            print(\"{} {}\", first > 8000, most < first * 3 / 2);\n\
        }\n";
    let image = compile_for(Os::Linux, src).expect("compiles");
    let ran = linux::run_all_full(&[image], None).remove(0);
    assert_eq!(ran.out, "true true\n", "{}", ran.err);
}

#[test]
fn the_clocks_say_something_sensible() {
    let src = "fn main() uses io {\n\
        let start = clock_ns(); let mut last = start; let mut fine = 0;\n\
        while fine < 100 && last - start < 5000000000 {\n\
        let now = clock_ns(); assert(now >= last, \"it went back\");\n\
        if now % 1000000 != 0 { fine += 1; } last = now; }\n\
        print(fine); print(now_ms()); }";
    for ran in run_everywhere("clocks", src, "") {
        let lines: Vec<&str> = ran.out.lines().collect();
        assert_eq!((lines[0], ran.code), ("100", 0), "{ran:?}");
        let said: i128 = lines[1].parse().expect("a number");
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let here = since.expect("after 1970").as_millis() as i128;
        // The clock of another system on this machine can be a little off.
        assert!((said - here).abs() < 24 * 3_600_000, "{said} and {here}");
    }
}

#[test]
fn a_line_of_the_input_can_be_long() {
    let src = "fn main() uses io {\n\
        for line in [read_line().unwrap(), read_line().unwrap()] {\n\
        print(\"{} {}\", len(line), line.slice(len(line) - 3, len(line))); }\n\
        print(read_line()); }";
    let input = format!("{}end\nshort\n", "x".repeat(300_000));
    for ran in run_everywhere("long-line", src, &input) {
        assert_eq!(ran.out, "300003 end\n5 ort\nNone\n");
    }
}

/// What Rust's `read_line` gives for the same input, on Windows as on Linux: the line with the
/// break it has. The function without an argument leaves the break out.
#[test]
fn a_line_of_the_input_is_read_as_it_is() {
    let whole = "use std::io;\nfn main() {\n    loop {\n        let mut s = String::new();\n        let n = io::stdin().read_line(&mut s).unwrap();\n        if n == 0 { break; }\n        println!(\"{} {:?}\", n, s);\n    }\n}\n";
    let bare = "fn main() uses io { while let some(line) = read_line() { print(\"{line:?}\"); } print(read_line()); }";
    let cases = [
        (
            "first\r\nsecond\nthird",
            "7 \"first\\r\\n\"\n7 \"second\\n\"\n5 \"third\"\n",
            "\"first\"\n\"second\"\n\"third\"\nNone\n",
        ),
        ("a\rb\r\n", "5 \"a\\rb\\r\\n\"\n", "\"a\\rb\"\nNone\n"),
        // At the end of the input a `\r` alone is no line break.
        ("x\r", "2 \"x\\r\"\n", "\"x\\r\"\nNone\n"),
        ("\n\r\n", "1 \"\\n\"\n2 \"\\r\\n\"\n", "\"\"\n\"\"\nNone\n"),
        ("\r", "1 \"\\r\"\n", "\"\\r\"\nNone\n"),
        ("", "", "None\n"),
    ];
    for (input, of_whole, of_bare) in cases {
        for (src, want) in [(whole, of_whole), (bare, of_bare)] {
            for ran in run_everywhere("exact-line", src, input) {
                assert_eq!((ran.out.as_str(), ran.code), (want, 0), "{input:?}");
            }
        }
    }
}

#[test]
fn a_variable_of_the_environment_is_found_by_its_whole_name() {
    let src =
        "fn main() uses io { print(env(\"GRAFT_TEST_PART\")); print(env(\"GRAFT_TEST_PARTY\")); }";
    let (dir, exe) = built("environment", src);
    let mut command = Command::new(&exe);
    command
        .env("GRAFT_TEST_PARTY", "a=b")
        .stdout(Stdio::piped());
    let child = graft::runner::start(&mut command).expect("runs");
    let done = child.wait_with_output().expect("ends");
    assert_eq!(text(&done.stdout), "None\nSome(\"a=b\")\n");
    let _ = std::fs::remove_dir_all(dir);
}

/// With a limit on the size of files, the system takes the first part of what is written and
/// refuses the rest.
#[cfg(target_os = "linux")]
#[test]
fn what_the_system_takes_only_in_part_is_not_forgotten() {
    let src = "fn main() uses io {\n\
        let text = repeat(\"x\", 5000);\n\
        match write_file(\"file\", text) { ok(_) => eprint(\"ok\"), err(e) => eprint(e) }\n\
        print(text); }";
    let (dir, exe) = built("in-part", src);
    let done = Command::new("bash")
        .args(["-c", "trap '' XFSZ; ulimit -f 1; \"$0\" > output"])
        .arg(&exe)
        .current_dir(&dir)
        .output()
        .expect("runs");
    let said = text(&done.stderr);
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(done.status.code(), Some(1), "{said}");
    assert_ne!(lines[0], "ok");
    assert!(
        lines[1].starts_with("error: cannot write the output"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// More memory than this in all, but never more at once than the program may have.
#[cfg(target_os = "linux")]
#[test]
fn large_blocks_go_back_to_the_system() {
    let src = "fn main() uses io {\n\
        let mut sum = 0;\n\
        for i in 0..30 { sum += len(repeat(\"x\", 70000000 + i * 1000000)); }\n\
        print(sum); }";
    let (dir, exe) = built("large-blocks", src);
    let done = Command::new("bash")
        .args(["-c", "ulimit -v 700000; exec \"$0\""])
        .arg(&exe)
        .output()
        .expect("runs");
    assert_eq!(
        (text(&done.stdout).as_str(), text(&done.stderr).as_str()),
        ("2535000000\n", "")
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The texts and the kinds of the errors of the system, as the library of Rust has them on the
/// system this runs on. A kind that this Rust does not know yet is left out.
#[test]
fn errors_of_the_system_have_the_texts_of_rust() {
    let numbers = match cfg!(windows) {
        true => "[0, 1, 2, 3, 4, 5, 8, 17, 32, 39, 53, 80, 87, 109, 112, 121, 123, 145, 183, 206, 267, 995, 10013, 10035, 10048, 10049, 10051, 10053, 10054, 10057, 10060, 10061, 11001, 99999]",
        false => "[0, 1, 2, 3, 4, 5, 11, 12, 13, 17, 18, 20, 21, 22, 24, 28, 32, 36, 39, 40, 41, 98, 99, 104, 110, 111, 113, 116, 133, 134, 99999]",
    };
    let src = format!(
        "fn main() {{ for n in {numbers} {{ let e = io::Error::from_raw_os_error(n); print(\"{{n}} {{e}} {{e.kind():?}}\"); }} }}"
    );
    let (dir, exe) = built("system-errors", &src);
    let done = Command::new(&exe).output().expect("runs");
    let said = text(&done.stdout);
    let mut count = 0;
    for line in said.lines() {
        let number = line.split(' ').next().unwrap_or_default();
        let e = std::io::Error::from_raw_os_error(number.parse().expect("a number"));
        let kind = format!("{:?}", e.kind());
        match kind.as_str() {
            "Uncategorized" => assert!(line.starts_with(&format!("{number} {e} ")), "{line}"),
            kind => assert_eq!(line, format!("{number} {e} {kind}")),
        }
        count += 1;
    }
    assert_eq!(count, numbers.split(',').count());
    let _ = std::fs::remove_dir_all(dir);
}

/// What `main` and `unwrap` say of an error is what `{:?}` writes, as in Rust.
#[test]
fn an_error_that_ends_the_program_is_written_with_debug() {
    let main = "fn main() -> Result<(), Box<dyn std::error::Error>> { let n: i32 = \"x\".parse()?; println!(\"{n}\"); Ok(()) }";
    for ran in run_everywhere("main-error", main, "") {
        let want = "Error: ParseIntError { kind: InvalidDigit }\n";
        assert_eq!((ran.err.as_str(), ran.code), (want, 1));
    }
    for (what, message) in [
        (
            "\"x\".parse::<i32>().unwrap()",
            "called `Result::unwrap()` on an `Err` value: ParseIntError { kind: InvalidDigit }",
        ),
        (
            "\"x\".parse::<i32>().expect(\"a number\")",
            "a number: ParseIntError { kind: InvalidDigit }",
        ),
        (
            "\"x\".chars().nth(5).map(|c| c as i32).unwrap()",
            "called `Option::unwrap()` on a `None` value",
        ),
        (
            "Ok::<i32, i32>(3).unwrap_err()",
            "called `Result::unwrap_err()` on an `Ok` value: 3",
        ),
        (
            "Err::<i32, _>(io::Error::other(\"much\")).unwrap()",
            "called `Result::unwrap()` on an `Err` value: Custom { kind: Other, error: \"much\" }",
        ),
    ] {
        let src = format!("use std::io;\nfn main() {{ let _x: i32 = {what}; }}");
        for ran in run_everywhere("unwrap-error", &src, "") {
            let first = ran.err.lines().next().unwrap_or_default();
            assert_eq!(
                (first, ran.code),
                (&*format!("error: {message}"), 101),
                "{what}"
            );
        }
    }
}
