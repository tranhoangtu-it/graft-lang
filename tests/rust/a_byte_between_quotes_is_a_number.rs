// `b'a'` is a `u8`: it is written out as a number and computes as one.
fn main() {
    println!("{}", b'a');
    println!("{:?}", b'a');
    println!("{:?}", [b'a', b'b']);
    let b = b'a';
    println!("{} {}", b, b + 1);
    println!("{}", b as char);
    println!("{} {} {} {}", b'\n', b'\\', b'\'', b'\x7f');
    println!("{}", b'\xff');
    println!("{}", b'a'.wrapping_add(200));
    println!("{:?}", b'z'.checked_add(200));
    println!("{}", (b'z' - b'a') as usize);
    let digits: Vec<u8> = vec![b'0', b'9', 55];
    println!("{:?}", digits);
    let n: u32 = digits.iter().map(|d| (d - b'0') as u32).sum();
    println!("{}", n);
    match b {
        b'a'..=b'z' => println!("small"),
        b'A' | b'B' => println!("capital"),
        _ => println!("other"),
    }
    println!("{}", b.is_ascii_lowercase());
    println!("{:x} {:08b}", b'a', b'a');
}
