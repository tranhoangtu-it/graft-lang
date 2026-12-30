use std::convert::TryFrom;
use std::convert::TryInto;
fn letter(n: u32) -> Result<char, std::char::CharTryFromError> { let c = char::try_from(n)?; Ok(c) }
fn any(n: u32) -> Result<char, Box<dyn std::error::Error>> { Ok(char::try_from(n)?) }
fn main() {
    println!("{:?} {} {}", char::try_from(0x41u32), char::try_from(0xD800u32).is_err(), char::try_from(0x110000u32).is_ok());
    for n in [0u32, 65, 0x7f, 0xD7A3, 0xD800, 0xDFFF, 0x1F600, 0x110000, u32::MAX] {
        println!("{:?} {:?} {:?} {:?}", char::from_u32(n), char::try_from(n), letter(n), any(n).map_err(|e| e.to_string()));
    }
    println!("{:?} {:?} {:?} {:?}", char::from_digit(7, 10), char::from_digit(11, 16), char::from_digit(11, 10), char::from_digit(35, 36));
    println!("{} {} {}", char::from(65u8), char::from(255u8) as u32, 'a' as u8);
    println!("{:?} {:?} {:?}", 'z'.to_digit(36), '8'.to_digit(8), 'F'.to_digit(16));
    let v: Vec<char> = [72u32, 0xD800, 105].iter().filter_map(|&n| char::from_u32(n)).collect();
    let w: Vec<char> = [72u32, 0xD800, 105].iter().map(|&n| char::try_from(n).unwrap_or('_')).collect();
    let x: Vec<char> = [72u8, 105].iter().map(|&b| char::from(b)).collect();
    println!("{v:?} {w:?} {x:?}");
    for c in ['a', 'é', '€', '\u{1F600}', '\0', 'ÿ', 'Ā'] {
        println!("{:?} {:?} {} {}", u8::try_from(c), u16::try_from(c), u32::from(c), c as u8);
        let b: u8 = c.try_into().unwrap_or(63);
        let d: Result<u8, _> = c.try_into();
        println!("{b} {}", d.is_ok());
    }
}



