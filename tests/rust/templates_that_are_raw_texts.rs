fn f(x: i32) -> i32 { println!("f{x}"); x }
fn main() {
    println!(r"{1}\{0}", f(1), f(2));
    let t = 1;
    println!(r#"{1}"{t}"{0}"#, f(1), f(2));
    println!(r"{b}\{a}\{{", a = f(1), b = f(2));
    println!("{b}{{{a}}}", a = f(1), b = f(2));
}
