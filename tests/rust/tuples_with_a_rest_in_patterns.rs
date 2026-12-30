// Compare with rustc: tuples with a rest in patterns.
#![allow(unused)]
fn kind(c: &[u8], flush: bool, straight: bool) -> &'static str {
    let mut v = c.to_vec();
    v.sort();
    match (v.as_slice(), flush, straight) {
        (_, true, true) => "straight flush",
        ([4, 1], ..) => "four",
        ([.., 3], .., false) => "ends in three",
        (.., true) => "straight",
        (_, true, ..) => "flush",
        _ => "high",
    }
}
fn main() {
    println!("{}", kind(&[1, 4], false, false));
    println!("{}", kind(&[4, 1], false, false));
    println!("{}", kind(&[1, 2, 3], false, false));
    println!("{}", kind(&[1, 2, 3], false, true));
    println!("{}", kind(&[1, 2, 5], true, false));
    println!("{}", kind(&[1, 2, 5], true, true));
    println!("{}", kind(&[1, 2, 5], false, false));
    let t = (1, "two".to_string(), 3.5, 'x', true);
    let (first, .., last) = t;
    println!("{first} {last}");
    let t = (1, "two".to_string(), 3.5, 'x', true);
    let (_, name, ..) = &t;
    println!("{name}");
    let (.., c, b) = t;
    println!("{c} {b}");
    if let (1, s, ..) = &t { println!("one {s}"); }
}
