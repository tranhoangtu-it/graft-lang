// Compare with rustc: a rest inside of other patterns.
#![allow(unused)]
fn f(v: Option<(i32, String, char)>) -> String {
    match v {
        Some((0, ..)) => "zero".into(),
        Some((n, s, ..)) if n > 10 => s,
        Some((.., 'x')) => "x".into(),
        Some((_, s, _)) => s + "!",
        None => "none".into(),
    }
}
fn g(r: Result<(i32, i32, i32), (String, i32)>) -> i32 {
    match r { Ok((a, ..)) => a, Err((_, n)) => n }
}
fn main() {
    println!("{}", f(Some((0, "a".into(), 'b'))));
    println!("{}", f(Some((11, "a".into(), 'b'))));
    println!("{}", f(Some((1, "a".into(), 'x'))));
    println!("{}", f(Some((1, "a".into(), 'y'))));
    println!("{}", f(None));
    println!("{} {}", g(Ok((1, 2, 3))), g(Err(("a".into(), 9))));
    let pairs = vec![(1, (2, 3, 4)), (5, (6, 7, 8))];
    for (a, (b, ..)) in &pairs { println!("{a} {b}"); }
    for &(a, (.., b)) in &pairs { println!("{a} {b}"); }
    for (i, (a, (b, .., c))) in pairs.iter().enumerate() { println!("{i} {a} {b} {c}"); }
    let mut it = pairs.iter();
    while let Some((a, (_, ..))) = it.next() { println!("{a}"); }
    let Some((x, ..)) = pairs.first() else { return };
    println!("{x}");
    println!("{}", matches!(pairs.last(), Some((5, ..))));
    println!("{}", pairs.iter().filter(|p| matches!(p, (_, (2, ..)))).count());
}
