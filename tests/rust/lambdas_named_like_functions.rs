fn main() {
    let count = |s: &str| s.chars().filter(|c| *c == 'a').count();
    println!("{}", count("banana"));
    let values = |s: &str| s.len() * 100;
    println!("{}", values("xy"));
    let abs = |x: i32| x + 1000;
    println!("{}", abs(-5));
    let max = |a: i32, b: i32| a * 100 + b;
    println!("{}", max(1, 2));
    let len = |s: &str| s.len() + 7;
    println!("{}", len("abc"));
    let clone = |s: &str| format!("{}{}", s, s);
    println!("{}", clone("abc"));
    let ok = |a: i32| a - 1;
    println!("{}", ok(5));
}
