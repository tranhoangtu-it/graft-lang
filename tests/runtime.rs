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
    let mut child = Command::new(&exe)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("runs");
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
    let done = Command::new(&exe).stdout(full).output().expect("runs");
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

const PATHS: &str = "fn told<T>(r: result<T, string>) -> string {
    return match r { ok(_) => \"fine\", err(why) => why };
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
    let done = Command::new(&exe).current_dir(&dir).output().expect("runs");
    let name = "x".repeat(300);
    let part = "long".repeat(30);
    let long = match cfg!(windows) {
        true => "no such file or folder",
        false => "the path is too long",
    };
    let want = format!(
        "fine\nfine\nfine\nfine\nfine\nfine\nok(\"inside\") true ok([\"file.txt\"])\nfine\n\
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
            let mut by_number: map<f64, i64> = new_map();\n\
            let mut by_bits: map<i64, i64> = new_map();\n\
            for i in 0..200000 {\n\
                by_number[to_f64(i) * 1024.0] = i;\n\
                by_bits[i << 44] = i;\n\
            }\n\
            let mut sum = 0;\n\
            for i in 0..200000 { sum += by_number[to_f64(i) * 1024.0] - by_bits[i << 44]; }\n\
            print(\"{} {} {}\", len(by_number), len(by_bits), sum);\n\
        }\n";
    let started = std::time::Instant::now();
    for ran in run_everywhere("near-keys", src, "") {
        assert_eq!(ran.out, "200000 200000 0\n", "{}", ran.err);
    }
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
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
