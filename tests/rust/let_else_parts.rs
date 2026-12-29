use std::collections::HashMap;
fn number(s: &str) -> Option<i64> { s.parse().ok() }
fn date(s: &str) -> i64 {
    let (Some(y), Some(m)) = (number(&s[0..4]), number(&s[5..7])) else { return -1; };
    y * 100 + m
}
fn both(a: Option<(i32, i32)>, b: Result<i32, String>) -> i32 {
    let (Some((x, y)), Ok(mut z)) = (a, b) else { return 0; };
    z += 1;
    x * y + z
}
fn command(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let [op, a, b] = w[..] else { return format!("{} words", w.len()); };
    format!("{op} of {a} and {b}")
}
fn main() {
    println!("{} {} {}", date("2024-07-01"), date("20x4-07-01"), date("2024-0a"));
    println!("{} {}", both(Some((2, 3)), Ok(4)), both(None, Ok(4)));
    println!("{} | {}", command("add 1 2"), command("stop"));
    let mut n: HashMap<&str, i64> = HashMap::new();
    for l in ["a 1", "b 2", "a 5"] {
        let [k, v] = l.split(' ').collect::<Vec<_>>()[..] else { continue };
        let v: i64 = v.parse().unwrap();
        *n.entry(k).or_insert(0) += v;
    }
    println!("{} {}", n["a"], n["b"]);
}
