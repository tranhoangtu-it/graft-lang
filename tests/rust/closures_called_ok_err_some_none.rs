fn apply(ok: impl Fn(i32) -> i32, err: fn(&str) -> String, n: i32) -> Result<i32, String> {
    if n > 0 { Ok(ok(n)) } else { Err(err("neg")) }
}
fn shout(s: &str) -> String { s.to_uppercase() }
fn main() {
    let some = |x: i32| x * 2;
    let none = || 0;
    let a: Option<i32> = Some(some(4));
    let b: Option<i32> = if none() == 0 { None } else { Some(none()) };
    println!("{:?} {:?}", a, b);
    println!("{:?} {:?}", apply(|x| x + 1, shout, 3), apply(|x| x + 1, shout, -3));
    let ok = |v: i32| -> Result<i32, String> { if v > -5 { Ok(v + 100) } else { Err("low".to_string()) } };
    let err = |m: &str| -> Result<i32, String> { if m.is_empty() { Ok(0) } else { Err(m.to_string()) } };
    println!("{:?} {:?}", ok(1), err("e"));
    let v: Vec<Option<i32>> = vec![1, 2, 3].into_iter().map(Some).collect();
    let w: Vec<Result<i32, String>> = vec![1, 2].into_iter().map(Ok).collect();
    println!("{:?} {:?}", v, w);
    let x = Some(some(1)).map(some).unwrap_or(none());
    println!("{}", x);
    let r: Result<i32, String> = Ok(1).and_then(ok).or_else(|_| err("no"));
    println!("{:?}", r);
    let none_count = v.iter().filter(|o| **o == None).count();
    println!("{}", none_count);
}
