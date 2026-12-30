// Compare with rustc: headers with braces in them.
#![allow(unused)]
#[derive(Clone, Copy, Debug)] struct P { x: i32, y: i32 }
fn a(v: &[P]) -> i32 { fn go(P { x, y }: P, [k]: [i32; 1]) -> i32 { let b = { x + y }; b * k } v.iter().map(|&p| go(p, [2])).sum() }
fn b(v: &[P]) -> i32 { fn go(P { x, y }: P, [k]: [i32; 1]) -> i32 { x - y - k } v.iter().map(|&p| go(p, [2])).sum() }
fn say(P { x, .. }: P) -> i32 { println!("say {x}"); x }
fn say2([x, _]: [i32; 2]) -> i32 { println!("say2 {x}"); x }
trait Mk { fn mk(p: P) -> Self where Self: Sized; fn two(&self, P { y, .. }: P) -> i32 where Self: Sized { y * self.one() } fn one(&self) -> i32; }
impl Mk for P { fn mk(P { x, y }: P) -> Self { P { x: y, y: x } } fn one(&self) -> i32 { self.x } }
fn shown<T>(P { x, .. }: P, t: T) -> String where T: std::fmt::Display + Clone { format!("{x}{}", t.clone()) }
fn main() {
    let v = vec![P { x: 1, y: 2 }, P { x: 5, y: 3 }];
    println!("{} {}", a(&v), b(&v));
    for n in v.iter().map(|&p| say(p)) { println!("{n}"); }
    for n in [[1, 2], [3, 4]].into_iter().map(say2).filter(|n| n % 3 == 0) { println!("{n}"); }
    let all: Vec<i32> = v.iter().map(|p| say(*p)).take(1).collect();
    println!("{all:?}");
    let m = <P as Mk>::mk(v[0]);
    println!("{m:?} {} {}", m.two(v[1]), shown(v[1], "z"));
}
