fn strip(mut s: &str) -> &str {
    s = s.trim_start();
    s = s.trim_end_matches('!');
    if let Some(rest) = s.strip_prefix("re:") {
        s = rest;
    }
    s
}

fn digits(mut s: &str) -> (u32, &str) {
    let mut n = 0;
    while let Some(c) = s.chars().next() {
        if !c.is_ascii_digit() {
            break;
        }
        n = n * 10 + c.to_digit(10).unwrap();
        s = &s[1..];
    }
    (n, s)
}

fn main() {
    let a = String::from("  re:hello!!!");
    println!("[{}] [{}]", strip(&a), a);
    let b = String::from("123abc");
    let (n, rest) = digits(&b);
    println!("{} [{}] [{}]", n, rest, b);
    let c = "42";
    println!("{:?} [{}]", digits(c), c);
}
