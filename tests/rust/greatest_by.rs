struct S { n: i64, w: f64 }
impl S { fn area(&self) -> f64 { self.w } }
fn a(all: &[S]) -> Option<&S> { all.iter().max_by(|a, b| a.area().partial_cmp(&b.area()).unwrap()) }
fn b(all: &[S]) -> Option<&S> { all.iter().max_by_key(|s| s.n) }
fn c(all: &[S]) -> Option<&S> { all.iter().min_by(|a, b| a.w.total_cmp(&b.w)) }
fn main() {
    let all = vec![S { n: 1, w: 2.5 }, S { n: 3, w: 1.5 }];
    println!("{:?} {:?} {:?}", a(&all).map(|s| s.n), b(&all).map(|s| s.w), c(&all).map(|s| s.n));
}
