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

#[test]
fn a_function_nobody_defined_is_reported_by_name() {
    let src = "fn helper() -> i64 { return 1; }\nfn main() { helper(); }\n";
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
