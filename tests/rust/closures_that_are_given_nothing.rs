// Compare with rustc: closures that are given nothing.
#![allow(unused)]
fn commit(ok: bool) -> Result<(), String> { if ok { Ok(()) } else { Err("bad".into()) } }
fn main() {
    println!("{:?}", commit(true).map(|()| String::from("committed")));
    println!("{:?}", commit(false).map(|()| 5));
    println!("{:?}", commit(true).and_then(|()| commit(false)).map_err(|e| e.len()));
    let f = |(a, b): (i32, i32), [c, d]: [i32; 2]| a + b + c + d;
    println!("{}", f((1, 2), [3, 4]));
}