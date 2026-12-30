// Compare with rustc: parameters lend their parts.
#![allow(unused)]
#[derive(Debug, Clone, Default)] struct S { a: String, b: Vec<i32>, n: i32 }
fn f<'a>(S { a, b, .. }: &'a S, k: usize) -> (&'a str, &'a [i32]) { (a.as_str(), &b[..k]) }
fn g(S { b, n, .. }: &mut S) -> &mut i32 { *n += 1; &mut b[0] }
fn h(&S { n, ref a, .. }: &S) -> String { a.repeat(n as usize) }
fn pick<'a>((a, b): (&'a S, &'a S)) -> &'a S { if a.n > b.n { a } else { b } }
fn main() {
    let mut s = S { a: "ab".into(), b: vec![1, 2, 3], n: 2 };
    println!("{:?}", f(&s, 2));
    *g(&mut s) = 50;
    println!("{:?} {}", s, h(&s));
    println!("{:?}", pick((&s, &S::default())));
}
