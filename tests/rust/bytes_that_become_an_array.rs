struct Header { size: u32, kind: u16, id: u64 }
fn header(b: &[u8]) -> Header {
    Header { size: u32::from_le_bytes(b[0..4].try_into().unwrap()), kind: u16::from_be_bytes(b[4..6].try_into().expect("two bytes")), id: u64::from_le_bytes(b[6..14].try_into().unwrap()) }
}
fn main() {
    let data: Vec<u8> = (1..=16).collect();
    let h = header(&data);
    println!("{} {} {}", h.size, h.kind, h.id);
    println!("{}", u128::from_be_bytes(data[..].try_into().unwrap()));
    println!("{}", i32::from_ne_bytes(data[4..8].try_into().unwrap()));
    let head: [u8; 4] = data[..4].try_into().unwrap();
    println!("{:?} {} {}", head, head.len(), head[3]);
    let all: [u8; 16] = data.try_into().unwrap();
    println!("{}", all.iter().map(|b| *b as u32).sum::<u32>());
    let words = vec!["a", "b"]; let two: [&str; 2] = words.try_into().unwrap(); println!("{:?}", two);
    let n: u8 = 300i32.try_into().unwrap_or(7); println!("{}", n);
    println!("{}", usize::from_le_bytes([1, 0, 0, 0, 0, 0, 0, 0]));
}
