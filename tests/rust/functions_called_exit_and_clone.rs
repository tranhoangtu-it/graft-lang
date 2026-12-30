
fn outer() -> i32 { fn exit(x: i32) -> i32 { x + 1 } exit(2) }
fn run(f: fn(i32) -> i32) -> i32 { f(3) }
fn clone(x: i32) -> i32 { x * 3 }
fn main() { println!("{} {} {}", 1, outer(), run(clone)); let v = vec![1]; println!("{:?}", v.clone()); }