fn skip_spaces(mut s: &str) -> &str {
    while s.starts_with(' ') {
        s = &s[1..];
    }
    s
}

fn main() {
    let padded = String::from("   text ");
    println!("[{}]", skip_spaces(&padded));
    println!("[{}]", padded);
}
