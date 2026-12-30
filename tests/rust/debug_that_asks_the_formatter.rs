use std::fmt;
struct A(i32);
impl fmt::Debug for A { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { if f.alternate() { write!(f, "A[\n    {}\n]", self.0) } else { write!(f, "A[{}]", self.0) } } }
struct N(String);
impl fmt::Debug for N { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.pad(&self.0) } }
struct K(f64);
impl fmt::Debug for K { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { match f.precision() { Some(p) => write!(f, "K{:.*}", p, self.0), None => write!(f, "K{}", self.0) } } }
#[derive(Debug)] struct D { a: A, n: N, k: Vec<K>, x: f64 }
#[derive(Debug, Clone, Copy, PartialEq)] enum Plain { X, Y(i32) }
fn main() {
    println!("{:?} {:#?} {:#?}", A(1), A(1), Some(A(1)));
    println!("[{:?}] [{:>5?}] [{:<5?}] [{:^5?}] [{:.1?}]", N("ab".into()), N("ab".into()), N("ab".into()), N("ab".into()), N("ab".into()));
    println!("{:?} {:.2?} {:?}", K(1.25), K(1.0), vec![K(1.0)]);
    let d = D { a: A(3), n: N("nn".into()), k: vec![K(1.0), K(2.5)], x: 0.123 };
    println!("{:?} | {:.1?} | {:#?}", d, d, d);
    println!("{:?} {:#?} {:?}", Plain::Y(3), Plain::Y(3), Plain::X);
    let e: Result<i32, A> = Err(A(5)); println!("{:?} {:?}", e, e.as_ref().err());
    let b: Box<dyn fmt::Debug> = Box::new(A(8)); println!("{:?} {:#?}", b, b);
    let v: Vec<Box<dyn fmt::Debug>> = vec![Box::new(A(8)), Box::new(3), Box::new("x")]; println!("{:?}", v);
}
