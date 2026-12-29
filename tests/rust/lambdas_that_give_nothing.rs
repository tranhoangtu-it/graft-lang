fn g(x: i32) -> Result<i32, String> { if x > 0 { Ok(x) } else { Err("low".into()) } }
fn f(x: i32) -> Result<(), String> { g(x).map(|_| ()) }
fn each(v: &[i32], act: impl Fn(i32)) { for x in v { act(*x); } }
fn main() { println!("{:?} {:?}", f(1), f(0)); each(&[1], |_| ()); each(&[1, 2], |x| println!("{x}")); if f(2).is_ok() { println!("ok"); } }

