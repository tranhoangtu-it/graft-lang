// Compare with rustc: alternatives that own.
#![allow(unused)]
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
enum E { A(D, i32), B { d: D, e: D }, C(Option<D>) }
fn f(e: E) { match e { E::A(d, _) | E::B { d, .. } => println!("d {}", d.0), E::C(Some(d)) => println!("c {}", d.0), E::C(None) => println!("none") } println!("after"); }
fn g(e: E) { if let E::A(d, 1) | E::B { e: d, .. } = e { println!("g {}", d.0); } else { println!("else"); } println!("after"); }
fn h(e: E) -> Option<D> { let (E::A(d, _) | E::B { d, .. }) = e else { println!("leave"); return None; }; println!("h"); Some(d) }
fn w(e: E) { match e { whole @ E::A(..) => { println!("whole"); f(whole) } x @ E::B { .. } => g(x), E::C(o @ Some(_)) => println!("{}", o.is_some()), E::C(n @ None) => println!("{}", n.is_none()) } }
fn main() {
    f(E::A(D("1"), 1)); f(E::B { d: D("2"), e: D("3") }); f(E::C(Some(D("4")))); f(E::C(None));
    g(E::A(D("5"), 1)); g(E::A(D("6"), 2)); g(E::B { d: D("7"), e: D("8") });
    let x = h(E::B { d: D("9"), e: D("10") });
    let y = h(E::C(Some(D("11"))));
    println!("{} {}", x.is_some(), y.is_some());
    w(E::A(D("12"), 3)); w(E::B { d: D("13"), e: D("14") }); w(E::C(Some(D("15")))); w(E::C(None));
    println!("end");
}
