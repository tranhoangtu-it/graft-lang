//! The programs in `tests/programs`: each one says in comments at its end what it
//! prints (`//> `), what it reports as errors (`//! `), the code it ends with unless
//! it is 0 (`//= `) and what it is given to read (`//< `). They are built both ways, run on the real system, and compared with the
//! reference interpreter as well when they stay within what it knows.

mod common;

use std::path::PathBuf;

use common::{interp, linux, on_big_stack, project_from, Ran};
use graft::link::Os;
use graft::runner::Input;

struct Case {
    name: String,
    src: String,
    want: Ran,
    stdin: String,
}

fn said(src: &str, mark: &str) -> String {
    src.lines()
        .filter_map(|l| l.strip_prefix(mark))
        .map(|l| format!("{}\n", l.strip_prefix(' ').unwrap_or(l)))
        .collect()
}

fn cases() -> Vec<Case> {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/programs");
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .expect("the folder of programs")
        .map(|e| e.expect("an entry").path())
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let src = std::fs::read_to_string(&path).expect("a program");
            let src = src.replace("\r\n", "\n");
            let code = said(&src, "//=");
            Case {
                name: path.file_stem().expect("a name").to_string_lossy().into(),
                want: Ran {
                    out: said(&src, "//>"),
                    err: said(&src, "//!"),
                    code: code.trim().parse().unwrap_or(0),
                },
                stdin: said(&src, "//<"),
                src,
            }
        })
        .collect()
}

fn image(case: &Case, os: Os, release: bool) -> Vec<u8> {
    let built = if release {
        common::compile_release_for(os, &case.src)
    } else {
        common::compile_for(os, &case.src)
    };
    built.unwrap_or_else(|d| panic!("{}: {}", case.name, d[0].to_human()))
}

fn check_all(run: impl Fn(&Case, bool) -> Ran) {
    let mut wrong = Vec::new();
    for case in cases() {
        for release in [false, true] {
            let got = run(&case, release);
            if got != case.want {
                let name = &case.name;
                wrong.push(format!(
                    "{name}, release {release}: {got:?}\nnot {:?}",
                    case.want
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn every_program_does_on_windows_what_it_says() {
    if !cfg!(windows) {
        return;
    }
    let dir = common::scratch_dir("programs");
    check_all(|case, release| {
        let exe = dir.join(format!("{}-{release}.exe", case.name));
        std::fs::write(&exe, image(case, Os::Windows, release)).expect("write the program");
        let input = Input {
            stdin: case.stdin.clone(),
            folder: Some(dir.clone()),
            ..Input::default()
        };
        common::run_exe(&exe, &input)
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_program_does_on_linux_what_it_says() {
    if !linux::available() {
        eprintln!("skipped: no Linux shell");
        return;
    }
    let all = cases();
    let mut jobs = Vec::new();
    for case in &all {
        for release in [false, true] {
            jobs.push(linux::Job {
                image: image(case, Os::Linux, release),
                stdin: case.stdin.clone(),
            });
        }
    }
    let ran = linux::run_jobs(&jobs, None);
    let mut wrong = Vec::new();
    for (i, got) in ran.into_iter().enumerate() {
        let case = &all[i / 2];
        if got != case.want {
            let name = &case.name;
            wrong.push(format!(
                "{name}, release {}: {got:?}\nnot {:?}",
                i % 2 == 1,
                case.want
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn the_interpreter_agrees_with_every_program_it_can_run() {
    on_big_stack(|| {
        let mut compared = 0;
        for case in cases() {
            // It knows no files, no input, no powers and no kinds of whole numbers.
            if [
                "files",
                "folders",
                "input",
                "json",
                "kinds",
                "numbers_of_two_kinds",
                "processes",
                "text",
                "time",
            ]
            .contains(&case.name.as_str())
            {
                continue;
            }
            let project = project_from(&case.src).unwrap_or_else(|d| panic!("{}", d.to_human()));
            let diags = graft::check::check_project(&project);
            assert!(diags.is_empty(), "{}: {}", case.name, diags[0].to_human());
            let got = interp::interpret_full(&project.items)
                .unwrap_or_else(|| panic!("{} takes too long to interpret", case.name));
            assert_eq!(got, case.want, "{}", case.name);
            compared += 1;
        }
        assert!(compared >= 8);
    });
}
