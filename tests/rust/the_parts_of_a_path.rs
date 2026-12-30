use std::cmp::Ordering;
use std::path::{Component, Path, PathBuf};
fn tidy(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            Component::Normal(name) => out.push(name),
            other => out.push(other.as_os_str()),
        }
    }
    out
}
fn main() {
    println!(
        "{:?}",
        tidy(Path::new("a/./b/../c"))
            .to_str()
            .unwrap()
            .replace('\\', "/")
    );
    println!(
        "{:?}",
        Path::new("a//b/")
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    );
    println!(
        "{:?} {:?}",
        Path::new("/usr/lib/x.so").strip_prefix("/usr"),
        Path::new("a/b").strip_prefix("b").is_err()
    );
    println!("{:?}", Path::new("./a").components().collect::<Vec<_>>());
    println!(
        "{:?} {:?}",
        Path::new("a/b.txt").file_name().and_then(|n| n.to_str()),
        Path::new("..").file_name()
    );
    println!(
        "{:?}",
        1.0f64
            .partial_cmp(&f64::NAN)
            .unwrap_or(std::cmp::Ordering::Equal)
            == Ordering::Equal
    );
    let p = PathBuf::from("dir").join("a.b.c");
    println!(
        "{:?} {:?}",
        p.extension().and_then(|e| e.to_str()),
        p.file_stem().unwrap().to_string_lossy()
    );
}
