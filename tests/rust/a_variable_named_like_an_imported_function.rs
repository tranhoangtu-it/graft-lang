mod util {
    pub fn count(v: &[i32]) -> usize {
        v.len()
    }
    pub fn name() -> String {
        "util".to_string()
    }
    pub fn total(v: &[i32]) -> i32 {
        v.iter().sum()
    }
    pub fn max(a: i32, b: i32) -> i32 {
        if a > b {
            a * 10
        } else {
            b * 10
        }
    }
}
use util::{count, name, total};
struct Row {
    count: usize,
    name: String,
    total: i32,
}
fn row(v: &[i32]) -> Row {
    let count = count(v);
    let name = name();
    let total = total(v);
    Row { count, name, total }
}
fn show(name: &str, count: usize) -> String {
    format!("{name}={count} {}", name.len() + count)
}
fn main() {
    let r = row(&[1, 2, 3]);
    println!("{} {} {}", r.count, r.name, r.total);
    let Row { count, name, total } = r;
    println!("{}", show(&name, count));
    println!("{total} {}", util::max(1, 2));
    let f = |total: i32| total + 1;
    println!("{}", f(total));
    for name in ["a", "b"] {
        print!("{name} ");
    }
    println!();
    match Some(count) {
        Some(count) if count > 2 => println!("big {count}"),
        Some(count) => println!("{count}"),
        None => println!("none"),
    }
    if let Some(name) = Some("x") {
        println!("{name}");
    }
    println!("{}", std::cmp::max(3, 4));
    println!("{}", 3.max(9));
    println!("{}", util::name());
}
