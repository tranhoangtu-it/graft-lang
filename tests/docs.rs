//! The programs in the documentation are compiled, so the pages cannot drift
//! away from the compiler. Each one must also be in canonical form, the form
//! `graft fmt` writes, because readers copy the style they see.

mod common;

use common::{project_from, run};
use graft::check::check_project;
use graft::printer;

const LANGUAGE: &str = include_str!("../docs/language.md");
const README: &str = include_str!("../README.md");
const README_VI: &str = include_str!("../docs/README.vi.md");

/// The fenced code blocks of a page that hold a whole program.
fn programs(page: &str) -> Vec<String> {
    let page = page.replace("\r\n", "\n");
    page.split("```rust\n")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .filter(|code| code.contains("fn main()"))
        .map(str::to_string)
        .collect()
}

#[test]
fn every_program_in_the_pages_compiles_and_is_canonical() {
    for (page, text, at_least) in [
        ("docs/language.md", LANGUAGE, 9),
        ("README.md", README, 1),
        ("docs/README.vi.md", README_VI, 1),
    ] {
        let found = programs(text);
        assert!(found.len() >= at_least, "{page} has {}", found.len());
        for src in found {
            let proj = project_from(&src).unwrap_or_else(|d| panic!("{page}: {}", d.to_human()));
            let errors: Vec<String> = check_project(&proj).iter().map(|d| d.to_human()).collect();
            assert!(errors.is_empty(), "{page}: {errors:?}\n{src}");
            assert_eq!(printer::print_file(&proj.items, &[]), src, "{page}");
        }
    }
}

#[test]
fn the_programs_of_the_language_page_print_what_they_should() {
    let printed: Vec<(String, i32)> = programs(LANGUAGE).iter().map(|src| run(src)).collect();
    let want = [
        "gcd of 12 and 18 is 6\ngcd of 24 and 18 is 6\ngcd of 36 and 18 is 18\n",
        "Point { x: 3, y: -4 } has x =    3 and 0.67\n[1.5, 2.0]\nab    |0042|ff\n",
        "area: 42\n",
        "Dot: 0.00\nCircle(1.0): 3.14\nBox(Size { width: 2.0, height: 3.0 }): 6.00\na few\n3.0\n",
        "[\"grafts\", \"twig\", \"blossom\", \"blossom\"]\nblossom\n4\n",
        "Date { year: 2026, month: 12 }\nerror: there is no month 13\nerror: `x` is not a number\n",
        "some(\"plum\")\n[2, 4]\nPair { first: 1, second: \"one\" }\n",
        "{\"the\": 2, \"cat\": 1, \"and\": 1, \"hat\": 1}\n2\nnone\nand cat hat the \n",
        "42\n",
    ];
    let want: Vec<(String, i32)> = want.iter().map(|s| (s.to_string(), 0)).collect();
    assert_eq!(printed, want);
}
