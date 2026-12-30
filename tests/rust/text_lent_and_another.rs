fn append<'a>(mut out: &'a mut String, other: &'a mut String, parts: &[&str]) {
    for (i, p) in parts.iter().enumerate() {
        if i == 2 {
            out.push('.');
            out = other;
            break;
        }
        out.push_str(p);
    }
    out.push('!');
}

fn trim<'a>(mut s: &'a mut String, t: &'a mut String) -> usize {
    *s = s.trim().to_string();
    if s.is_empty() {
        s = t;
        *s = String::from("empty");
    }
    s.len()
}

fn main() {
    let mut a = String::new();
    let mut b = String::from("b");
    append(&mut a, &mut b, &["x", "y", "z"]);
    println!("{} {}", a, b);
    let mut e = String::from("   ");
    println!("{} [{}] [{}]", trim(&mut e, &mut a), e, a);
}
