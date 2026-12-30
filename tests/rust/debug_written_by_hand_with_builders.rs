use std::fmt;
struct P { x: i32, y: f64, name: String }
impl fmt::Debug for P {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("P").field("x", &self.x).field("y", &self.y).field("name", &self.name).finish()
    }
}
struct Empty;
impl fmt::Debug for Empty { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_struct("Empty").finish() } }
struct Open { a: Option<i32> }
impl fmt::Debug for Open { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_struct("Open").field("a", &self.a).finish_non_exhaustive() } }
#[derive(Debug)]
struct Outer { p: P, all: Vec<P>, maybe: Option<Empty>, o: Open, t: (P, i32) }
fn p(x: i32) -> P { P { x, y: x as f64 / 2.0, name: format!("n{x}") } }
fn main() {
    println!("{:?}", p(1)); println!("{:#?}", p(1));
    println!("{:?} {:#?}", Empty, Empty);
    let o = Outer { p: p(2), all: vec![p(3), p(4)], maybe: Some(Empty), o: Open { a: Some(1) }, t: (p(5), 6) };
    println!("{:?}", o); println!("{:#?}", o);
    println!("{:?} {:#?}", Some(p(1)), Some(p(1)));
    let r = &o.p; println!("{r:?} {}", format!("{:?}", r).len());
    assert_eq!(format!("{:?}", p(7)), "P { x: 7, y: 3.5, name: \"n7\" }");
}
