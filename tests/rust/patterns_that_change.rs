#[derive(Debug, Clone)]
enum Shape { Circle(i64), Path(Vec<i64>), Named { name: String, size: i64 }, Nothing }

fn area(s: Shape) -> i64 {
    match s {
        Shape::Circle(mut r) => { r += 1; r * r }
        Shape::Path(mut points) => { points.push(100); points.iter().sum() }
        Shape::Named { mut name, mut size } => { name.push('!'); size += 1; size + name.len() as i64 }
        Shape::Nothing => 0,
    }
}
fn both(a: Option<(i32, i32)>, b: Result<i32, String>) -> i32 {
    let (Some((mut x, y)), Ok(mut z)) = (a, b) else { return 0; };
    z += 1;
    x *= 2;
    x * y + z
}
fn halve(o: Option<i64>) -> i64 {
    let Some(mut n) = o else { return -1 };
    let mut steps = 0;
    while n > 1 { n /= 2; steps += 1; }
    steps
}
fn main() {
    let all = vec![Shape::Circle(2), Shape::Path(vec![1, 2]), Shape::Named { name: "ab".to_string(), size: 4 }, Shape::Nothing];
    for s in &all { println!("{}", area(s.clone())); }
    println!("{:?}", all);
    let o = Some(5);
    if let Some(mut v) = o { v += 1; println!("{v}"); }
    println!("{:?}", o);
    if let Some((mut a, b)) = Some((1, 2)) { a += b; println!("{a}"); }
    println!("{} {}", both(Some((2, 3)), Ok(4)), both(None, Ok(4)));
    println!("{} {}", halve(Some(1000)), halve(None));
    let words = Some(vec!["a".to_string()]);
    if let Some(mut w) = words.clone() { w.push("b".to_string()); println!("{}", w.join("-")); }
    println!("{:?}", words);
    let mut pairs = vec![(1, "x".to_string()), (2, "y".to_string())];
    while let Some((mut k, mut t)) = pairs.pop() { k *= 10; t.push('z'); println!("{k}{t}"); }
    for (i, mut n) in [3, 4].into_iter().enumerate() { n += i; print!("{n} "); }
    println!();
}
