// The bytes of a text are of the kind `u8`, also where they are only read by their position.
fn digits(s: &str) -> u32 {
    let b = s.as_bytes();
    let mut n = 0;
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        n = n * 10 + (b[i] - b'0') as u32;
        i += 1;
    }
    n
}

fn check(s: &str) -> u8 {
    let b = s.as_bytes();
    let mut sum = 0;
    for i in 0..b.len() {
        sum ^= b[i];
    }
    println!("{} {}", sum, !sum);
    sum
}

fn main() {
    let s = String::from("a\u{ff}b");
    let b = s.as_bytes();
    println!("{} {} {}", b[2].wrapping_add(200), !b[1], b.len());
    let first = b[0];
    println!("{} {:?}", first.wrapping_mul(3), first.checked_add(200));
    println!("{} {}", digits("1234x"), check("graft"));
    let t = "x=\u{e9}";
    println!("{} {}", t.as_bytes()[2].leading_ones(), t.as_bytes()[2] as i8);
    let line = "GET /index";
    let bytes = line.as_bytes();
    match bytes[0] {
        b'G' => println!("get"),
        b'P' => println!("post"),
        _ => println!("other"),
    }
    println!("{} {}", bytes[4] == b'/', bytes[5] as char);
}
