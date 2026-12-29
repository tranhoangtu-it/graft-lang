//! The linker: reusing a buffer must not leak a previous image into the next
//! one, and a call to a function nobody defined is an error, not a bad jump.

mod common;

use graft::build::Compilation;
use graft::link::{link, link_into, Os, Placed, Program};

fn compiled(os: Os, src: &str) -> Compilation {
    let proj = common::project_from(src).expect("parses");
    let sigs = graft::check::signatures(&proj.items);
    graft::build::compile(os, &proj.items, &sigs, "main").expect("compiles")
}

fn files() -> Vec<String> {
    vec!["test.gft".to_string()]
}

/// Large enough to need more pages than `SMALL`: images grow by whole pages, so
/// a few extra functions would leave an ELF file at the same length.
fn big() -> String {
    let mut src = String::from(
        "struct Pt { x: i64, y: i64 }\n\
         fn mk(a: i64, b: i64) -> Pt { return Pt { x: a, y: b }; }\n\
         fn greet() uses io { print_text(\"hello, linker\\n\"); }\n",
    );
    for k in 0..300 {
        src.push_str(&format!(
            "fn f{k}(x: i64) -> i64 {{ return x * {k} + 1; }}\n"
        ));
    }
    src.push_str("fn main() uses io { let p = mk(1, 2); greet(); print(p.x + p.y); }\n");
    src
}

const SMALL: &str = "fn main() uses io { print(7); }\n";

#[test]
fn a_reused_buffer_holds_exactly_the_new_image() {
    for os in [Os::Windows, Os::Linux] {
        let (big, small) = (compiled(os, &big()), compiled(os, SMALL));
        let (big, small) = (big.program(files()), small.program(files()));
        let fresh_big = link(os, &big).expect("link");
        let fresh_small = link(os, &small).expect("link");
        assert!(
            fresh_big.len() > fresh_small.len(),
            "the first image is larger"
        );
        let mut buffer = Vec::new();
        link_into(os, &big, &mut buffer).expect("link");
        assert!(buffer == fresh_big, "the first image is whole");
        link_into(os, &small, &mut buffer).expect("link");
        assert!(
            buffer == fresh_small,
            "no byte of the larger image survives"
        );
        link_into(os, &big, &mut buffer).expect("link");
        assert!(buffer == fresh_big, "the buffer grows again");
    }
}

/// The number in `len` bytes at `at`.
fn number(image: &[u8], at: usize, len: usize) -> usize {
    let bytes = image[at..at + len].iter().rev();
    bytes.fold(0, |n, b| n << 8 | usize::from(*b))
}

#[test]
fn a_windows_image_can_be_moved_and_says_where_it_holds_addresses() {
    let src = "const NAMES: vec<string> = [\"one\", \"two\", \"three\"];\n\
        fn main() uses io { print(NAMES); }\n";
    for (src, addresses) in [(src, 3), (SMALL, 0)] {
        let image = link(Os::Windows, &compiled(Os::Windows, src).program(files())).expect("link");
        let header = number(&image, 0x3C, 4);
        let optional = header + 24;
        assert_eq!(
            number(&image, header + 22, 2) & 1,
            0,
            "relocations are there"
        );
        // High-entropy addresses, a random place, data that is not run.
        assert_eq!(number(&image, optional + 70, 2) & 0x160, 0x160);
        let directory = optional + 112 + 5 * 8;
        let (rva, len) = (
            number(&image, directory, 4),
            number(&image, directory + 4, 4),
        );
        let sections = optional + number(&image, header + 20, 2);
        let file_offset = |rva: usize| {
            (0..number(&image, header + 6, 2))
                .map(|i| sections + 40 * i)
                .find(|s| {
                    let start = number(&image, s + 12, 4);
                    (start..start + number(&image, s + 16, 4)).contains(&rva)
                })
                .map(|s| rva - number(&image, s + 12, 4) + number(&image, s + 20, 4))
                .expect("inside a section")
        };
        let base = number(&image, optional + 24, 8);
        let mut at = file_offset(rva);
        let end = at + len;
        let mut found = 0;
        while at < end {
            let (page, size) = (number(&image, at, 4), number(&image, at + 4, 4));
            for entry in (at + 8..at + size).step_by(2) {
                let entry = number(&image, entry, 2);
                if entry >> 12 == 10 {
                    let held = number(&image, file_offset(page + (entry & 0xFFF)), 8);
                    let text = file_offset(held - base);
                    let len = number(&image, text, 8);
                    let text = &image[text + 8..text + 8 + len];
                    assert!([&b"one"[..], b"two", b"three"].contains(&text));
                    found += 1;
                }
            }
            at += size;
        }
        assert_eq!(found, addresses);
    }
}

#[test]
fn nothing_in_a_windows_image_is_both_written_and_run() {
    const RUN: usize = 0x2000_0000;
    const WRITE: usize = 0x8000_0000;
    let image = link(Os::Windows, &compiled(Os::Windows, &big()).program(files())).expect("link");
    let header = number(&image, 0x3C, 4);
    let sections = header + 24 + number(&image, header + 20, 2);
    let count = number(&image, header + 6, 2);
    let mut seen = Vec::new();
    for at in (0..count).map(|i| sections + 40 * i) {
        let name = String::from_utf8_lossy(&image[at..at + 8]).replace('\0', "");
        let may = number(&image, at + 36, 4) & (RUN | WRITE);
        let want = match name.as_str() {
            ".text" => RUN,
            ".bss" | ".data" => WRITE,
            _ => 0,
        };
        assert_eq!(may, want, "{name}");
        seen.push(name);
    }
    for name in [".text", ".rdata", ".idata"] {
        assert!(seen.iter().any(|s| s == name), "no {name} in {seen:?}");
    }
}

#[test]
fn a_function_nobody_defined_is_reported_by_name() {
    let src = "fn helper() -> i64 { return 1; }\nfn main() { let _ = helper(); }\n";
    let whole = compiled(Os::host(), src);
    let program = whole.program(files());
    let without = |name: &str| Program {
        files: files(),
        functions: program
            .functions
            .iter()
            .copied()
            .filter(|p: &Placed| p.code.name != name)
            .collect(),
        entry: program.entry.clone(),
    };
    let err = link(Os::host(), &without("helper")).expect_err("helper is missing");
    assert_eq!(err, "undefined function `helper`");
}

#[test]
fn text_data_keeps_its_place_when_functions_share_the_image() {
    let src = "fn a() uses io { print_text(\"first\\n\"); }\n\
        fn b() uses io { print_text(\"second\\n\"); }\n\
        fn main() uses io { b(); a(); b(); }\n";
    let (out, code) = common::run(src);
    assert_eq!((out.as_str(), code), ("second\nfirst\nsecond\n", 0));
}

/// `compile` makes the notes itself that a check would have left in the trees, and threads
/// that compile one function for several types share its tree.
#[test]
fn a_function_nobody_checked_is_compiled_for_many_types_at_once() {
    let values = "1 1.5 true \"a\" [1] [1.5] [true] [\"a\"] some(1) some(1.5) some(true) [[1]]";
    let calls = values.split(' ').map(|x| format!("print(many({x}));\n"));
    let clones = "out.push(clone(x));\n".repeat(40);
    let src = format!(
        "fn many<T>(x: T) -> i64 {{\nlet mut out: vec<T> = [];\n{clones}return len(out);\n}}\n\
         fn main() uses io {{\n{}}}\n",
        calls.collect::<String>()
    );
    for _ in 0..40 {
        compiled(Os::host(), &src);
    }
}

/// Whether the file has this name with a zero after it, as import tables have them.
fn names(image: &[u8], name: &str) -> bool {
    let wanted = [name.as_bytes(), &[0]].concat();
    image.windows(wanted.len()).any(|w| w == wanted)
}

#[test]
fn an_executable_names_the_functions_of_windows_it_calls_and_no_others() {
    let image = |src: &str| {
        let built = compiled(Os::Windows, src);
        built.link(files()).expect("links")
    };
    let plain = image("fn main() { print(1); }");
    let sleeps = image("fn main() { sleep_ms(1); }");
    assert!(names(&plain, "WriteFile") && !names(&plain, "Sleep"));
    assert!(names(&sleeps, "Sleep") && names(&sleeps, "KERNEL32.dll"));
    // What looks functions up while it runs is taken for harmful by some scanners.
    for image in [plain, sleeps] {
        assert!(!names(&image, "GetProcAddress") && !names(&image, "LoadLibraryA"));
    }
}
