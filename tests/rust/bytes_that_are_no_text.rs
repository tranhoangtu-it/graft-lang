use std::string::FromUtf8Error;
fn text(b: Vec<u8>) -> Result<String, FromUtf8Error> { String::from_utf8(b) }
fn part(b: &[u8]) -> Result<&str, std::str::Utf8Error> { std::str::from_utf8(b) }
fn any(b: Vec<u8>) -> Result<usize, Box<dyn std::error::Error>> {
    let s = String::from_utf8(b)?;
    Ok(s.len())
}
fn any2(b: &[u8]) -> Result<usize, Box<dyn std::error::Error>> { Ok(std::str::from_utf8(b)?.len()) }
fn main() {
    let cases: Vec<Vec<u8>> = vec![
        vec![b'h', 0xff, b'i'], vec![b'n', 0xc3, 0xa9, 0xe2, 0x82], vec![0xe2, 0x28, 0xa1], vec![0xf0, 0x9f, 0x98],
        vec![0xf0, 0x9f, 0x98, 0x80], vec![0xf0, 0x9f, 0x41], vec![0xed, 0xa0, 0x80], vec![0xc0, 0x80], vec![0xf5, 0x80, 0x80, 0x80],
        vec![0xe0, 0x80, 0x80], vec![0xf4, 0x90, 0x80, 0x80], vec![b'a', 0x80, 0x80, b'b'], vec![0xc3], vec![], vec![0xf0, 0x80, 0x80, 0x80],
        vec![b'x', 0xe2, 0x82, b'y', 0xf0, 0x9f, 0x98, b'z', 0xc3],
    ];
    for c in &cases {
        match String::from_utf8(c.clone()) {
            Ok(s) => println!("ok {s:?}"),
            Err(e) => {
                println!("{e} | {e:?}");
                let u = e.utf8_error();
                println!("{} {:?} {u}", u.valid_up_to(), u.error_len());
                println!("{:?} {}", e.as_bytes(), String::from_utf8_lossy(e.as_bytes()));
                let back: String = e.into_bytes().iter().map(|&b| b as char).collect();
                println!("{}", back.len());
            }
        }
        match std::str::from_utf8(c) {
            Ok(s) => println!("ok {s}"),
            Err(e) => println!("{e} | {e:?} | {}", e.valid_up_to()),
        }
        println!("{:?}", String::from_utf8_lossy(c).chars().map(|c| c as u32).collect::<Vec<_>>());
    }
    println!("{:?}", text(vec![65, 66]));
    println!("{:?}", part(&[65, 200]).is_err());
    println!("{}", any(vec![1, 200]).unwrap_err());
    println!("{}", any2(&[1, 200]).unwrap_err());
    let s = String::from_utf8(vec![0xff, 0x41]).unwrap_or_else(|e| String::from_utf8_lossy(&e.into_bytes()).into_owned());
    println!("{s}");
    let m = String::from_utf8(vec![0xff]).map_err(|e| e.to_string());
    println!("{m:?}");
    println!("{}", String::from_utf8(vec![0xff]).is_err());
    println!("{:?}", String::from_utf8(vec![72, 105]).ok());
}
