// The bytes of a text are of the kind u8, as the ones written with a `b` are.
fn checksum(text: &str) -> u8 {
    let mut sum: u8 = 0;
    for b in text.bytes() {
        sum = sum.wrapping_add(b);
    }
    sum
}

fn main() {
    let s = "az";
    let b = s.as_bytes()[0];
    println!("{} {} {}", b, b'a', b as char);
    println!("{} {:?}", b.wrapping_add(200), b.checked_add(200));
    println!("{} {}", "abc".as_bytes()[0].wrapping_mul(3), s.as_bytes()[1].rotate_left(3));
    for c in s.bytes() {
        print!("{} {} ", c, c.wrapping_mul(3));
    }
    println!();
    let v: Vec<u8> = s.bytes().collect();
    println!("{:?} {} {}", v, v[1].wrapping_add(v[1]), v.iter().map(|&x| x as u32).sum::<u32>());
    println!("{}", (b - b'a') as usize);
    println!("{} {}", b'a' + 1, b'a'.wrapping_add(200));
    let w = b"hi";
    println!("{} {} {}", w.len(), w[0], w[1].wrapping_add(200));
    let raw = b"\x00\xffz";
    println!("{:?} {} {:?}", raw, raw[1].wrapping_add(2), raw[2].checked_mul(3));
    let t: Vec<u8> = vec![b'x', 121];
    println!("{:?}", t);
    println!("{:?}", s.bytes().map(|b| b.wrapping_add(200)).collect::<Vec<u8>>());
    println!("{:?}", "az".bytes().map(|b| b.checked_add(200)).collect::<Vec<_>>());
    println!("{}", "hello".bytes().fold(0u8, |a, b| a.wrapping_add(b)));
    println!("{} {}", checksum("hello"), checksum(""));
    println!("{:?}", "hello".bytes().map(|b| b.rotate_left(3)).collect::<Vec<_>>());
    println!("{:?}", "hi".bytes().map(|b| !b).collect::<Vec<_>>());
    println!("{:?}", "hi".bytes().rev().map(|b| b.wrapping_sub(105)).collect::<Vec<_>>());
    println!("{:?}", s.bytes().filter(|b| b.is_ascii_lowercase()).map(|b| b.to_ascii_uppercase() as char).collect::<String>());
    println!("{}", s.bytes().map(|b| b as u32).sum::<u32>());
    println!("{:?}", s.bytes().max().map(|m| m.wrapping_add(200)));
    println!("{}", s.bytes().any(|b| b.checked_add(134).is_none()));
    let owned = String::from("hi").into_bytes();
    println!("{} {}", owned.len(), owned[0].wrapping_add(200));
    let q = String::from_utf8(vec![104, 105]).unwrap();
    println!("{} {}", q, String::from_utf8(owned).unwrap());
    let digit = b'7';
    println!("{} {}", (digit - b'0') as i32 * 2, digit.is_ascii_digit());
    match s.as_bytes()[1] {
        b'a'..=b'm' => println!("first half"),
        other => println!("{}", other.wrapping_add(200)),
    }
}
