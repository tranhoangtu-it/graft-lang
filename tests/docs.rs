//! The programs in the documentation are compiled, so the pages cannot drift
//! away from the compiler. Each one must also be in canonical form, the form
//! `graft fmt` writes, because readers copy the style they see.

mod common;

use common::{project_from, run};
use graft::check::check_project;
use graft::printer;

const LANGUAGE: &str = include_str!("../docs/language.md");
const GUIDE: &str = include_str!("../docs/guide.md");
const PROTOCOL: &str = include_str!("../docs/protocol.md");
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
        ("docs/language.md", LANGUAGE, 10),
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
        "8 1\n277677923\n849130000000000000000100000000\n",
        "THE CAT AND THE HAT AND THE MAT\n55 25 [25, 16, 9, 4, 1]\n(\"the\", 3)\n55 [4, 9] Some(16)\n",
        "0 1 1 2 3 [2, 3, 5, 7, 11, 13, 17, 19]\n0 2 [8, 34, 144]\n",
        "Point { x: 3, y: -4 } has x =    3 and 0.67\n[1.5, 2.0] text c\nab    |0042|ff\n",
        "area: 42\n",
        "Dot: 0.00\nCircle(1.0): 3.14\nBox { width: 2.0, height: 3.0 }: 6.00\na few 8, an even number many\n2.5\n3\n",
        "42\nhello world\nbye\n`add` needs something else\n",
        "[\"grafts\", \"twig\", \"blossom\", \"blossom\"]\nblossom\n4\n",
        "ann 500\nbob -50\n4\n",
        "ann 120\nbob 5\n1\n",
        "first and second\nsecond is over\nfirst is over\n",
        "Date { year: 2026, month: 12 }\nerror: there is no month 13\nerror: `x` is not a number\n",
        "50\nno number: invalid digit found in string, or Number(ParseIntError { kind: InvalidDigit })\n101 is not a percentage, or Range(101)\nnothing to add, or \"nothing to add\"\n",
        "Some(\"plum\")\n[2, 4]\nPair { first: 1, second: \"one\" } 1\n",
        "[\"alder\", \"birch\"]\n6 0.75\n",
        "circle of 2 has 12.57\nhello has 6.00\ncircle of 1.5 has 7.07\ncircle of 3 28.3\n",
        "{\"the\": 2, \"cat\": 1, \"and\": 1, \"hat\": 1}\n2 0\nand1 cat1 hat1 the2 \n{\"cat\": [12]}\n",
        "[{\"name\":\"Ada\",\"age\":36,\"mail\":null}]\nErr(\"invalid value: integer `300`, expected u8 at `age`\")\n1\n2\n{\"items\":[{\"n\":1},{\"n\":2}],\"total\":2}\n",
        "true\n",
        "5050 Some(\"numbers.txt\") Some(\"txt\")\n",
        "1 ASH\n2 BIRCH\n2 14 1 alder\n",
        "2.5s 2500\n2027-01-01T15:04:05+07:00 2 2026-12-29T08:04:05Z\n",
        "[9, 6, 6, 4] 25\n13\n",
        "[4, 25, 168, 1229]\n",
        "42\n",
        "got one\ngot two\n",
        "give an address, such as 127.0.0.1:8080\n",
    ];
    let want: Vec<(String, i32)> = want.iter().map(|s| (s.to_string(), 0)).collect();
    assert_eq!(printed, want);
}

/// The page for agents is written the short way, which is not the canonical one.
/// The guide is written the way someone who knows Rust writes, so its programs are not in the
/// form of `graft fmt`, but each of them is right.
#[test]
fn every_program_of_the_guide_compiles() {
    let folder = common::scratch_dir("guide-programs");
    let found = programs(GUIDE);
    assert!(found.len() >= 2, "the guide has {}", found.len());
    for (i, src) in found.iter().enumerate() {
        let file = folder.join(format!("program{i}.gft"));
        std::fs::write(&file, src).expect("a file");
        let checked = std::process::Command::new(env!("CARGO_BIN_EXE_graft"))
            .arg("check")
            .arg(&file)
            .output()
            .expect("graft runs");
        let said = String::from_utf8_lossy(&checked.stderr);
        assert!(checked.status.success(), "{said}\n{src}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_program_of_the_guide_does_what_it_should() {
    let program = programs(GUIDE).swap_remove(0);
    let input = "3 2\n1 2\n3 4\n5 6\n0 0\n3 4\n1 1\nb,a,b\n";
    for ran in common::run_everywhere("guide", &program, input) {
        assert_eq!(ran.out, "  a 1\n  b 2\n3 3 [6] 5.00\n6 1\n", "{}", ran.err);
    }
}

/// The requests and the answers of the session on the protocol page.
fn session() -> (Vec<String>, Vec<String>) {
    let page = PROTOCOL.replace("\r\n", "\n");
    let block = page.rsplit("```console\n").next().expect("a session");
    let block = block.split("```").next().expect("its end");
    let (mut asked, mut answered) = (Vec::new(), Vec::new());
    let mut is_request = true;
    for line in block.lines() {
        if let Some(new) = line.strip_prefix("> ") {
            is_request = true;
            asked.push(new.to_string());
        } else if let Some(new) = line.strip_prefix("< ") {
            is_request = false;
            answered.push(new.to_string());
        } else {
            let last = if is_request {
                asked.last_mut()
            } else {
                answered.last_mut()
            };
            last.expect("the start of the line")
                .push_str(line.trim_start());
        }
    }
    (asked, answered)
}

/// The answer without the numbers that are others each time, or on each system.
fn steady(answer: &str) -> String {
    let mut out = answer.to_string();
    for key in ["\"us\":", "\"run_us\":", "\"bytes\":"] {
        if let Some(at) = out.find(key) {
            let from = at + key.len();
            let digits = out[from..].bytes().take_while(u8::is_ascii_digit).count();
            out.replace_range(from..from + digits, "0");
        }
    }
    out
}

#[test]
fn the_session_of_the_protocol_page_goes_as_it_says() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let (asked, answered) = session();
    assert!(asked.len() > 4 && asked.len() == answered.len());
    let dir = common::scratch_dir("protocol-page");
    let hello = "fn greet(n: i64) {\n    print(n);\n}\n\nfn main() uses io {\n    greet(7);\n}\n";
    assert!(
        README.replace("\r\n", "\n").contains(hello),
        "the README has the same program"
    );
    std::fs::write(dir.join("hello.gft"), hello).expect("written");
    let mut serve = Command::new(env!("CARGO_BIN_EXE_graft"))
        .arg("serve")
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("starts");
    let mut input = serve.stdin.take().expect("an input");
    input
        .write_all((asked.join("\n") + "\n").as_bytes())
        .expect("asked");
    drop(input);
    let out = serve.wait_with_output().expect("ends").stdout;
    let got: Vec<String> = String::from_utf8_lossy(&out).lines().map(steady).collect();
    let want: Vec<String> = answered.iter().map(|a| steady(a)).collect();
    assert_eq!(got, want);
    std::fs::remove_dir_all(&dir).expect("removed");
}
