fn main() {
    let t = String::from("b a c");
    let mut rest = &t[..];
    let mut best = &rest[..1];
    while rest.len() > 2 {
        rest = &rest[2..];
        if rest[..1] < *best {
            best = &rest[..1];
        }
    }
    println!("{} {}", best, rest);
}
