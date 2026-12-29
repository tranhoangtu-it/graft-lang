//! Source text, patches and numbers that ask for more than there is: the compiler answers
//! with an error, soon, and so does a compiled program.

mod common;

use std::time::{Duration, Instant};

use common::{on_big_stack, project_from, run_full};
use graft::check::check_project;
use graft::diag::Diagnostic;
use graft::json;
use graft::patch::parse_patch;
use graft::project;

/// The errors of a program, which have to be there at once.
fn errors(src: String) -> Vec<Diagnostic> {
    let started = Instant::now();
    let found = on_big_stack(move || match project_from(&src) {
        Ok(p) => check_project(&p),
        Err(d) => vec![*d],
    });
    let took = started.elapsed();
    // It takes long only where nothing stops it; a busy computer needs a while as well.
    assert!(took < Duration::from_secs(40), "{took:?}");
    found
}

fn codes(src: String) -> Vec<String> {
    errors(src).into_iter().map(|d| d.code).collect()
}

#[test]
fn a_constant_cannot_grow_without_end() {
    let mut src = "const A0: vec<i64> = [1, 1];\n".to_string();
    let mut ty = "vec<i64>".to_string();
    for i in 1..30 {
        ty = format!("vec<{ty}>");
        src += &format!("const A{i}: {ty} = [A{}, A{}];\n", i - 1, i - 1);
    }
    let found = errors(src);
    assert!(
        found.iter().any(|d| d.message.contains("too large")),
        "{found:?}"
    );
    let circle = "const A: i64 = B + 1;\nconst B: i64 = A * 2;\n".to_string();
    let found = errors(circle);
    assert!(found[0].message.contains("depends on itself"), "{found:?}");
    let chain = (1..3000).map(|i| format!("const C{i}: i64 = C{} + 1;\n", i - 1));
    let chain = format!("const C0: i64 = 0;\n{}", chain.collect::<String>());
    assert!(codes(chain).iter().all(|c| c == "E0211"));
}

#[test]
fn a_type_cannot_double_with_every_level() {
    let mut src = "struct S0 { a: i64, b: i64 }\n".to_string();
    for i in 1..60 {
        src += &format!("struct S{i} {{ a: S{}, b: S{} }}\n", i - 1, i - 1);
    }
    src += "fn f(s: &S59) {}\n";
    // The first one that is too large is to blame, and none of those made of it.
    let found = errors(src);
    let what: Vec<_> = found
        .iter()
        .map(|d| (d.code.as_str(), d.node.as_str()))
        .collect();
    assert_eq!(what, [("E0409", "S16")]);
}

#[test]
fn the_variables_of_a_function_have_to_fit_on_the_stack() {
    let mut src = "struct S0 { a: i64, b: i64 }\n".to_string();
    for i in 1..15 {
        src += &format!("struct S{i} {{ a: S{}, b: S{} }}\n", i - 1, i - 1);
    }
    src += "fn f(s: &S14) {\n";
    for i in 0..20 {
        src += &format!("    let v{i} = s;\n");
    }
    let found = errors(src + "}\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("take 5120 KiB"), "{found:?}");
}

#[test]
fn a_message_stays_short_whatever_it_is_about() {
    let name = "x".repeat(200_000);
    let found = errors(format!("fn main() uses io {{ print({name}); }}"));
    let shown = found[0].to_json();
    assert!(shown.len() < 10_000, "{}", shown.len());
}

#[test]
fn json_that_goes_too_deep_is_refused() {
    let deep = |n: usize| format!("{}1{}", "[".repeat(n), "]".repeat(n));
    assert!(json::parse(&deep(100)).is_ok());
    let refused = on_big_stack(move || json::parse(&deep(1_000_000)).map(|_| ()));
    assert!(refused.is_err());
    // Characters past U+FFFF come in two halves, and only so.
    let text = |t: &str| json::parse(t).map(|j| j.as_str().map(str::to_string));
    assert_eq!(text("\"\\ud83d\\ude00\""), Ok(Some("😀".to_string())));
    for half in [
        "\"\\ud83d\"",
        "\"\\ude00\"",
        "\"\\ud83dx\"",
        "\"\\u12\"",
        "\"\\u+123\"",
    ] {
        assert!(text(half).is_err(), "{half}");
    }
}

#[test]
fn a_patch_with_a_slip_in_it_is_refused() {
    for wrong in [
        r#"[{"op":"insert","at":"","indx":2,"with":"fn f() {}"}]"#,
        r#"[{"op":"insert","at":"","index":"2","with":"fn f() {}"}]"#,
        r#"[{"op":"insert","at":"","index":-1,"with":"fn f() {}"}]"#,
        r#"[{"op":"delete","at":5}]"#,
        r#"[{"op":"delete"}]"#,
        r#"{"patches":[]}"#,
    ] {
        assert!(parse_patch(wrong).is_err(), "{wrong}");
    }
    let fine = "\u{feff}{\"op\":\"delete\",\"at\":\"f\",\"expect_hash\":\"0\"}";
    assert_eq!(parse_patch(fine).map(|ops| ops.len()), Ok(1));
}

#[test]
fn a_list_of_an_impossible_size_is_no_memory() {
    for list in ["[0; 1 << n]", "[\"a\"; 1 << n]", "[[0; 9]; 1 << n - 2]"] {
        let src = format!(
            "fn main() uses io {{ let n = 61 + len(args()); let v = {list}; print(len(v)); }}"
        );
        let ran = run_full(&src);
        assert_eq!(
            (ran.err.as_str(), ran.code),
            ("error: out of memory\n", 101),
            "{list}"
        );
    }
    let ran = run_full("fn main() uses io { print(len(repeat(\"ab\", 1 << 62))); }");
    assert_eq!(
        (ran.err.as_str(), ran.code),
        ("error: out of memory\n", 101)
    );
}

#[test]
fn a_link_leads_to_no_file_outside_of_the_project() {
    let dir = common::scratch_dir("links");
    let root = dir.join("project");
    std::fs::create_dir_all(&root).expect("a folder");
    std::fs::write(root.join("main.gft"), "fn main() {}\n").expect("written");
    std::fs::write(root.join("kept.gft"), "fn kept() {}\n").expect("written");
    std::fs::write(dir.join("secret.gft"), "fn secret() {}\n").expect("written");
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    #[cfg(windows)]
    use std::os::windows::fs::symlink_file as symlink;
    // Windows lets only some users make links.
    if symlink(root.join("kept.gft"), root.join("inside.gft")).is_ok() {
        assert!(project::load(&root).is_ok());
        symlink(dir.join("secret.gft"), root.join("outside.gft")).expect("a link");
        let refused = project::load(&root).err().expect("refused");
        assert!(refused.contains("outside of the project"), "{refused}");
    }
    std::fs::remove_dir_all(&dir).expect("removed");
}

#[cfg(unix)]
#[test]
fn only_the_user_can_look_into_the_folder_of_a_program_that_is_run_once() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = graft::testing::Scratch::new("limits").expect("a folder");
    let folder = scratch.exe.parent().expect("a folder").to_path_buf();
    let mode = std::fs::metadata(&folder)
        .expect("it is there")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
    drop(scratch);
    assert!(!folder.exists());
}
