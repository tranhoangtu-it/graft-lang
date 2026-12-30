// Compare with rustc: functions of traits with patterns.
#![allow(unused)]
#[derive(Clone, Copy)] struct P { x: i32, y: i32 }
trait V { fn both(&self, P { x, y }: P, &(a, ..): &(i32, i32)) -> i32 { x - y + a } fn name(&self) -> i32 { 3 } }
struct S; struct T; impl V for S {} impl V for T { fn both(&self, P { x, .. }: P, _: &(i32, i32)) -> i32 { x * 100 } }
fn all(v: &dyn V) -> i32 { v.both(P { x: 5, y: 2 }, &(1, 2)) }
fn gen<T: V>(v: &T) -> i32 { v.both(P { x: 5, y: 2 }, &(1, 2)) }
fn main() { println!("{} {} {} {}", all(&S), all(&T), gen(&S), gen(&T)); }

