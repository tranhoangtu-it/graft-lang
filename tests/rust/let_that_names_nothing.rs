// Compare with rustc: let that names nothing.
#![allow(unused)]
#[derive(Debug, PartialEq, Clone, Copy)]
enum Mode { On, Off }
struct P { m: Mode }
fn f(m: Mode) -> i32 { let Mode::On = m else { return 0; }; 1 }
fn g(o: Option<i32>) -> &'static str { let None = o else { return "some"; }; "none" }
fn say() -> i32 { println!("said"); 3 }
fn run(ok: bool) -> Result<i32, String> { let v: Result<i32, &str> = if ok { Ok(1) } else { Err("no") }; let Ok(_) = v else { return Err("left".to_string()) }; Ok(5) }
fn main() {
    println!("{} {}", f(Mode::On), f(Mode::Off));
    println!("{} {}", g(Some(1)), g(None));
    let (_, _) = (say(), say());
    let P { .. } = P { m: Mode::On };
    println!("{:?} {:?}", run(true), run(false));
    for i in 0..3 { let 1 = i else { continue; }; println!("{i}"); }
}
