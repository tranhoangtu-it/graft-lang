fn main() {
    let parse = |s: &str| -> u32 { s.parse().unwrap_or(0) };
    let small = |s: &str| -> i8 { if s.is_empty() { return 9; } let n = s.parse().unwrap_or(-1); n };
    let big = |s: &str| -> i64 { s.parse().unwrap_or(0) };
    let pair = |s: &str| -> (u8, u16) { (s.parse().unwrap_or(1), s.parse().unwrap_or(2)) };
    let some = |s: &str| -> Option<u8> { s.parse().ok() };
    let res = |s: &str| -> Result<u8, String> { s.parse::<u8>().map_err(|e| e.to_string()) };
    let res2 = |s: &str| -> Result<u8, std::num::ParseIntError> { let n = s.parse()?; Ok(n) };
    let text = |s: &str| -> String { format!("<{s}>") };
    let half = |x: f64| -> f64 { x / 2.0 };
    let none = |s: &str| -> bool { s.is_empty() };
    for s in ["300", "-5", "", "4000000000", "70000", "12"] {
        println!("{} {} {} {:?} {:?} {:?} {:?} {} {} {}", parse(s), small(s), big(s), pair(s), some(s), res(s), res2(s), text(s), half(3.0), none(s));
    }
    let offset = 5u8;
    let add = move |s: &str| -> u8 { s.parse().unwrap_or(1) + offset };
    println!("{} {}", add("300"), add("3"));
    let list: Vec<u16> = ["1", "70000"].iter().map(|s| -> u16 { s.parse().unwrap_or(3) }).collect();
    println!("{list:?}");
    let t: f32 = "x".parse().unwrap_or_else(|_| 0.25);
    println!("{t}");
}
