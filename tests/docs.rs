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
        ("docs/language.md", LANGUAGE, 5),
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
        "6\n6\n18\n",
        "area: 42\n",
        "diagonal\n34\n",
        "-1\n10\n",
        "30\ngraft a branch!\n3\n",
    ];
    let want: Vec<(String, i32)> = want.iter().map(|s| (s.to_string(), 0)).collect();
    assert_eq!(printed, want);
}
