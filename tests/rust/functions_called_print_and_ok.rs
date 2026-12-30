use std::collections::HashMap;
#[derive(Debug)] struct Stack { items: Vec<i32> }
fn len(s: &Stack) -> usize { s.items.len() }
fn print(s: &Stack) { println!("{:?} {}", s.items, len(s)); }
fn format(n: i32) -> String { format!("<{n}>") }
fn panic(msg: &str) -> Result<i32, String> { Err(format!("panic: {msg}")) }
fn ok<T>(x: T) -> Result<T, String> { Ok(x) }
fn some(x: i32) -> Option<i32> { if x > 0 { Some(x) } else { None } }
fn none() -> Option<i32> { None }
fn err(m: &str) -> Result<i32, String> { Err(m.to_string()) }
fn exit(code: i32) -> i32 { code * 2 }
fn assert(x: bool, what: &str) { println!("{what}: {}", if x { "yes" } else { "no" }); }
fn clone(x: &Stack) -> Stack { Stack { items: x.items.iter().map(|i| i + 1).collect() } }
fn to_string(n: i32) -> String { format!("n{n}") }
fn collect(m: &HashMap<String, i32>, out: &mut Vec<String>) { for (k, v) in m { out.push(format!("{k}{v}")); } out.sort(); }
fn main() {
    let s = Stack { items: vec![1, 2] };
    print(&s); print(&clone(&s));
    println!("{} {}", format(3), vec![1, 2].iter().map(|x| format(*x)).collect::<Vec<_>>().join(""));
    println!("{:?} {:?} {:?} {:?}", panic("x"), ok(5), some(-1).or(some(2)), none());
    match err("bad") { Ok(n) => println!("{n}"), Err(e) => println!("{e}") }
    println!("{}", exit(4)); assert(s.items.len() == 2, "two"); assert!(true); assert_eq!(1, 1);
    println!("{} {}", to_string(4), 5.to_string());
    let mut out = vec![]; let mut m = HashMap::new(); m.insert("k".to_string(), 1); collect(&m, &mut out); println!("{:?}", out);
    let v: Vec<String> = [1, 2].iter().copied().map(to_string).collect(); println!("{:?}", v);
    let all: Result<Vec<i32>, String> = vec![1, 2].into_iter().map(|x| ok(x)).collect(); println!("{:?}", all);
}