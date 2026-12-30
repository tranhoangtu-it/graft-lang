// Compare with rustc: what a pattern leaves is still there.
#![allow(unused)]
#[derive(Debug, Clone)] struct S { a: String, b: String, n: i32 }
fn main() {
    let s = S { a: "a".into(), b: "b".into(), n: 3 };
    let S { a, .. } = s;
    println!("{a} {} {}", s.b, s.n);
    let t = (String::from("x"), String::from("y"), 5);
    let (x, ..) = t;
    println!("{x} {} {}", t.1, t.2);
    let S { ref a, ref mut b, .. } = S { a: "q".into(), b: "w".into(), n: 1 };
    b.push('!');
    println!("{a}{b}");
}
