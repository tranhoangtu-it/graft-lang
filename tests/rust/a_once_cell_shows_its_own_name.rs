use std::cell::OnceCell;
use std::sync::OnceLock;
#[derive(Debug)]
struct S {
    a: OnceCell<i32>,
    b: OnceLock<i32>,
}
fn main() {
    let once: OnceCell<String> = OnceCell::new();
    println!("{once:?}");
    println!(
        "{:?} {:?}",
        once.set("first".into()),
        once.set("second".into())
    );
    println!("{once:?}");
    let s = S {
        a: OnceCell::new(),
        b: OnceLock::new(),
    };
    s.b.set(4).unwrap();
    println!("{s:?}");
}
