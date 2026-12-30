// `i16::MIN` and `u8::MAX` as ends of a range in a pattern, and a number in base 8.
fn sign(n: i32) -> &'static str {
    match n {
        i32::MIN..=-1 => "less",
        0 => "none",
        _ => "more",
    }
}

fn grade(text: &str) -> u8 {
    // The pattern says that a `u8` is read.
    match text.parse() {
        Ok(200..=u8::MAX) => 1,
        Ok(n) => n,
        Err(_) => 0,
    }
}

fn half(n: Option<i16>) -> u8 {
    match n {
        Some(i16::MIN..=0) => 1,
        Some(1..=i16::MAX) => 2,
        _ => 3,
    }
}

fn may(mode: u32) -> String {
    let mut out = String::new();
    for shift in [6, 3, 0] {
        let part = mode >> shift & 0o7;
        out.push(if part & 0o4 != 0 { 'r' } else { '-' });
        out.push(if part & 0o2 != 0 { 'w' } else { '-' });
        out.push(if part & 0o1 != 0 { 'x' } else { '-' });
    }
    out
}

fn main() {
    println!("{} {} {}", sign(-5), sign(0), sign(9));
    println!("{} {} {}", grade("201"), grade("7"), grade("300"));
    println!("{} {} {}", half(Some(-9)), half(Some(7)), half(None));
    println!("{} {} {}", may(0o754), may(0o600), 0o1_7u8);
}
