//! Programs that leave out what Rust asks for run all the same, without a word about it.

mod common;

use std::process::Command;

/// What `graft run` prints for this program.
fn said(name: &str, text: &str) -> String {
    let folder = common::scratch_dir(&format!("left-out-{name}"));
    let file = folder.join("main.gft");
    std::fs::write(&file, text).expect("a file");
    let ran = Command::new(env!("CARGO_BIN_EXE_graft"))
        .arg("run")
        .arg(&file)
        .output()
        .expect("graft runs");
    let _ = std::fs::remove_dir_all(&folder);
    let errors = String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success() && errors.is_empty(), "{errors}");
    String::from_utf8_lossy(&ran.stdout).replace("\r\n", "\n")
}

#[test]
fn the_greatest_of_a_list_needs_no_unwrap_where_a_number_is_wanted() {
    let text = r#"
fn main() {
    let v = vec![3, 1, 2];
    let m = v.iter().max();
    if m > 2 { println!("big"); }
    let total = v.iter().sum::<i32>() - v.iter().min();
    println!("{} {}", m, total);
    let width = ["a", "bcd"].iter().map(|s| s.len()).max();
    println!("{:>width$}|", "x");
    let best = v.iter().max_by_key(|x| (**x - 2).abs());
    println!("{}", best + 1);
    let w: i64 = v.iter().max();
    print(w, v.iter().min());
    println!("{} {:?}", v.iter().max(), v.iter().max());
}
"#;
    assert_eq!(
        said("greatest", text),
        "big\n3 5\n  x|\n2\n3 1\n3 Some(3)\n"
    );
}
