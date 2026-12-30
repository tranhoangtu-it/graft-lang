use std::io::{self, ErrorKind};
fn go(n: i32) -> io::Result<i32> {
    if n < 0 { return Err(io::Error::new(ErrorKind::InvalidData, format!("bad {n}"))); }
    if n == 0 { return Err(ErrorKind::NotFound.into()); }
    if n > 9 { return Err(io::Error::other("much")); }
    if n == 7 { return Err(io::Error::from(ErrorKind::PermissionDenied)); }
    Ok(n)
}
fn main() {
    for n in [-1, 0, 5, 7, 12] {
        match go(n) {
            Ok(x) => println!("{x}"),
            Err(e) => println!("{:?} | {e} | {e:?} | {}", e.kind(), e.kind() == ErrorKind::InvalidData),
        }
    }
    let e = go(-3).unwrap_err();
    println!("{:#?}", e);
    println!("{:?} {:?}", e.raw_os_error(), e.get_ref().map(|r| r.to_string()));
    match e.kind() { ErrorKind::NotFound => println!("nf"), ErrorKind::InvalidData | ErrorKind::InvalidInput => println!("inv"), _ => println!("other") }
    if let Some(inner) = e.into_inner() { println!("{inner}"); }
}
