//! The linker: reusing a buffer must not leak a previous image into the next
//! one, and a call to a function nobody defined is an error, not a bad jump.

mod common;

use common::project_from;
use graft::codegen::FnCode;
use graft::link::{link, link_into, Os};

fn codes(src: &str) -> Vec<FnCode> {
    let proj = project_from(src).expect("parses");
    let sigs = graft::check::signatures(&proj.items);
    proj.items
        .iter()
        .filter_map(|f| graft::lower::compile_item(f, &sigs).expect("codegen"))
        .collect()
}

const BIG: &str = "struct Pt { x: i64, y: i64 }\n\
    fn mk(a: i64, b: i64) -> Pt { return Pt { x: a, y: b }; }\n\
    fn greet() uses io { print_text(\"hello, linker\\n\"); }\n\
    fn main() uses io { let p = mk(1, 2); greet(); print(p.x + p.y); }\n";

const SMALL: &str = "fn main() uses io { print(7); }\n";

#[test]
fn a_reused_buffer_holds_exactly_the_new_image() {
    let (big, small) = (codes(BIG), codes(SMALL));
    let fresh_small = link(Os::host(), &small).expect("link");
    let mut buffer = Vec::new();
    link_into(Os::host(), &big, &mut buffer).expect("link");
    assert_eq!(buffer, link(Os::host(), &big).expect("link"));
    assert!(
        buffer.len() > fresh_small.len(),
        "the first image is larger"
    );
    link_into(Os::host(), &small, &mut buffer).expect("link");
    assert_eq!(buffer, fresh_small, "no byte of the larger image survives");
    link_into(Os::host(), &big, &mut buffer).expect("link");
    assert_eq!(buffer, link(Os::host(), &big).expect("link"));
}

#[test]
fn a_function_nobody_defined_is_reported_by_name() {
    let mut only_main =
        codes("fn helper() -> i64 { return 1; }\nfn main() uses io { print(helper()); }\n");
    only_main.retain(|f| f.name == "main");
    let err = link(Os::host(), &only_main).expect_err("helper is missing");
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
