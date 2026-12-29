use std::collections::HashMap; use std::fmt::{Debug, Display};
trait Shape { type Unit: Display; fn area(&self) -> f64; fn unit(&self) -> Self::Unit; }
struct Sq(f64); struct Dot; impl Shape for Sq { type Unit = String; fn area(&self) -> f64 { self.0 * self.0 } fn unit(&self) -> String { "m2".into() } } impl Shape for Dot { type Unit = char; fn area(&self) -> f64 { 0.0 } fn unit(&self) -> char { '-' } }
fn tell<S: Shape>(s: &S) -> String { let u: S::Unit = s.unit(); format!("{:.1}{}", s.area(), u) }
trait Store { type Key; type Val; fn put(&mut self, k: Self::Key, v: Self::Val) -> Option<Self::Val>; fn all(&self) -> Vec<(&Self::Key, &Self::Val)>; }
#[derive(Default)] struct Mem(HashMap<String, i32>); impl Store for Mem { type Key = String; type Val = i32; fn put(&mut self, k: String, v: i32) -> Option<i32> { self.0.insert(k, v) } fn all(&self) -> Vec<(&String, &i32)> { let mut v: Vec<_> = self.0.iter().collect(); v.sort(); v } }
fn fill<S: Store>(s: &mut S, items: Vec<(S::Key, S::Val)>) -> usize where S::Key: Debug { let mut again = 0; for (k, v) in items { if s.put(k, v).is_some() { again += 1; } } again }
fn first_key<S>(s: &S) -> Option<S::Key> where S: Store, S::Key: Clone + Ord { s.all().into_iter().map(|(k, _)| k.clone()).min() }
trait Machine { type State: Copy + PartialEq + Debug; type Input; const START: Self::State; fn step(s: Self::State, i: &Self::Input) -> Self::State; }
struct Door; #[derive(Clone, Copy, PartialEq, Debug)] enum D { Open, Shut } impl Machine for Door { type State = D; type Input = bool; const START: D = D::Shut; fn step(s: D, push: &bool) -> D { match (s, push) { (D::Shut, true) => D::Open, (D::Open, true) => D::Shut, (s, false) => s } } }
fn run<M: Machine>(inputs: &[M::Input]) -> Vec<M::State> { let mut s = M::START; let mut out = vec![s]; for i in inputs { s = M::step(s, i); out.push(s); } out }
fn main() { println!("{} {}", tell(&Sq(2.0)), tell(&Dot)); let mut m = Mem::default(); println!("{}", fill(&mut m, vec![("b".into(), 1), ("a".into(), 2), ("b".into(), 3)])); println!("{:?} {:?}", first_key(&m), m.all()); println!("{:?}", run::<Door>(&[true, false, true, true])); }
