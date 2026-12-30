// Compare with rustc: let leaves the rest in place.
#![allow(unused)]
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn main() {
    let t = (D("1"), D("2"), D("3"));
    let (a, ..) = t;
    println!("a {}", a.0);
    {
        let (_, .., c) = (D("4"), D("5"), D("6"));
        println!("c {}", c.0);
    }
    match (D("7"), 1, D("8")) { (d, 1, ..) => println!("m {}", d.0), _ => {} }
    if let (.., d) = (D("9"), D("10")) { println!("i {}", d.0); }
    let o = Some((D("11"), D("12")));
    if let Some((x, ..)) = o { println!("o {}", x.0); }
    let s = Some(D("13"));
    if let w @ Some(_) = s { println!("w {}", w.is_some()); }
    println!("end");
}
