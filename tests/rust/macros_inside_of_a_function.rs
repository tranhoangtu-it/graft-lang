fn main() {
    let factor = 10;
    macro_rules! scale { ($x:expr) => { $x * factor } }
    println!("{}", scale!(2 + 1));
    let mut log: Vec<String> = Vec::new();
    macro_rules! note { ($($a:tt)*) => { log.push(format!($($a)*)) } }
    note!("one {}", 1);
    note!("two");
    println!("{:?}", log);
    let items = vec![1, 2, 3];
    for item in &items { println!("{}", scale!(*item)); }
    let f = |x: i32| scale!(x);
    println!("{}", f(5));
}
