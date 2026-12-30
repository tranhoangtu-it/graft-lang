struct S { k: i64, n: String }
impl Drop for S { fn drop(&mut self) { println!("drop {} {}", self.k, self.n); } }
enum St { Idle, Busy(S, u32), Done(S) }
fn step(s: St) -> St { match s { St::Busy(s, n) if n < 2 => St::Busy(s, n + 1), St::Busy(s, _) => St::Done(s), St::Idle => St::Busy(S { k: 7, n: "x".into() }, 0), St::Done(s) if s.k > 100 => { println!("big"); St::Done(s) } St::Done(_) => St::Idle } }
fn two(a: Option<S>, b: Option<S>) -> Vec<S> { let mut v = vec![]; match (a, b) { (Some(x), Some(y)) if x.k < y.k => { v.push(y); v.push(x); } (Some(x), _) if x.k == 9 => v.push(x), (Some(x), Some(y)) => { v.push(x); drop(y); } (_, Some(y)) => v.push(y), _ => {} } v }
fn look(o: Option<S>) { match o { Some(s) if s.k > 3 => println!("look {}", s.k), Some(s) if s.k > 1 => { let t = s; println!("t {}", t.k); } _ => println!("none") } println!("after"); }
fn main() {
    let mut st = St::Idle; for i in 0..6 { println!("step {}", i); st = step(st); }
    println!("--"); let m = |k: i64| Some(S { k, n: format!("n{}", k) });
    for (a, b) in [(1, 2), (2, 1), (9, 0), (0, 4)] { let v = two(if a > 0 { m(a) } else { None }, if b > 0 { m(b) } else { None }); println!("{} {:?}", v.len(), v.iter().map(|s| s.k).collect::<Vec<_>>()); }
    for k in 0..5 { look(m(k)); }
    let mut held = m(5); if let Some(s) = held.take() { println!("{}", s.n); } let z = match m(6) { Some(s) if s.n.len() > 1 => s.n.clone(), Some(_) => String::new(), None => "no".into() }; println!("{}", z);
}
