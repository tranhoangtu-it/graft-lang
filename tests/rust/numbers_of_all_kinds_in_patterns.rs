// Compare with rustc: numbers of all kinds in patterns.
#![allow(unused)]
fn kind(n: u64, m: i8, b: u8) -> &'static str {
    match (n, m, b) { (0, ..) => "zero", (u64::MAX, ..) => "max", (_, -128, _) => "least", (.., b'0'..=b'9') => "digit", (1..=9, 0, x) if x > 200 => "few", (.., 255) => "full", _ => "none" }
}
fn big(n: u128) -> u8 { match n { 0 => 0, x @ 1..=9 => x as u8, 340282366920938463463374607431768211455 => 255, _ => 10 } }
fn f(t: (f64, i32)) -> String { match t { (x, 0) if x.is_nan() => "nan".into(), (x, n @ (1 | -1)) => format!("{x}{n}"), (x, _) if x > 1.5 => "gt".into(), (_, n) => n.to_string() } }
fn main() {
    println!("{} {} {} {} {} {} {}", kind(0, 1, 1), kind(u64::MAX, 1, 1), kind(5, -128, 1), kind(5, 0, b'5'), kind(5, 0, 201), kind(50, 0, 255), kind(50, 0, 0));
    println!("{} {} {} {}", big(0), big(7), big(u128::MAX), big(100));
    println!("{} {} {} {}", f((f64::NAN, 0)), f((1.0, -1)), f((2.0, 7)), f((1.0, 7)));
    let r = "42".parse::<u8>();
    match r { Ok(n @ (40 | 42)) => println!("hit {}", n as u32 * 10), Ok(n) => println!("{n}"), Err(e) => println!("{e}") }
    match "300".parse::<u8>() { Ok(n) => println!("{n}"), Err(ref e) if e.to_string().contains("large") => println!("large"), Err(e) => println!("{e}") }
    let (q, r) = (17 / 5, 17 % 5); let (q2, .., r2) = (q, 0, 0, r);
    println!("{q2}{r2}");
    match (7u8.checked_sub(9), 7u8.checked_add(9)) { (Some(a), _) | (None, Some(a)) => println!("{a}"), (None, None) => println!("no") }
    match 5i64.cmp(&3) { std::cmp::Ordering::Less => println!("lt"), o @ std::cmp::Ordering::Greater => println!("{o:?}"), _ => {} }
}
