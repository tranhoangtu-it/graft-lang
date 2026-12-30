use std::fmt;
trait Shape { const NAME: &'static str; fn area(&self) -> f64; fn describe(&self) -> String { format!("{} with {:.1}", Self::NAME, self.area()) } fn unit() -> Self where Self: Sized; }
trait Priced { const NAME: &'static str; fn area(&self) -> f64 { 100.0 } fn describe(&self) -> String { format!("priced {}", self.area()) } }
#[derive(Debug, Clone, PartialEq)] struct Sq(f64);
#[derive(Debug, Clone)] struct Rect { w: f64, h: f64 }
impl Shape for Sq { const NAME: &'static str = "square"; fn area(&self) -> f64 { self.0 * self.0 } fn unit() -> Self { Sq(1.0) } }
impl Priced for Sq { const NAME: &'static str = "cheap square"; }
impl Shape for Rect { const NAME: &'static str = "rect"; fn area(&self) -> f64 { self.w * self.h } fn unit() -> Self { Rect { w: 1.0, h: 2.0 } } }
impl Rect { fn describe(&self) -> String { format!("own {}x{}", self.w, self.h) } fn unit(n: f64) -> Rect { Rect { w: n, h: n } } }
impl fmt::Display for Sq { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "Sq<{}>", <Self as Shape>::describe(self)) } }
fn all<T: Shape>(x: &T) -> String { format!("{} {} {}", T::NAME, x.describe(), T::unit().area()) }
fn price<T: Priced + ?Sized>(x: &T) -> String { x.describe() }
fn dynp(x: &dyn Priced2) -> String { x.name() }
trait Priced2 { fn name(&self) -> String; }
trait Named2 { fn name(&self) -> String; }
impl Priced2 for Sq { fn name(&self) -> String { "p2".into() } }
impl Named2 for Sq { fn name(&self) -> String { "n2".into() } }
fn main() {
    let s = Sq(2.0); let r = Rect { w: 2.0, h: 3.0 };
    println!("{} | {}", Shape::describe(&s), Priced::describe(&s));
    println!("{} | {}", <Sq as Shape>::NAME, <Sq as Priced>::NAME);
    println!("{} | {}", all(&s), price(&s));
    println!("{} | {}", r.describe(), Shape::describe(&r));
    println!("{:?} | {:?}", Rect::unit(4.0), <Rect as Shape>::unit());
    println!("{} {}", all(&r), s);
    println!("{} {}", dynp(&s), Named2::name(&s));
    let v: Vec<Box<dyn Named2>> = vec![Box::new(Sq(1.0)), Box::new(s.clone())];
    println!("{}", v.iter().map(|x| x.name()).collect::<Vec<_>>().join("+"));
    let names: Vec<String> = vec![Sq(1.0), Sq(3.0)].iter().map(|x| <Sq as Shape>::describe(x)).collect();
    println!("{:?}", names);
    let f = <Sq as Priced2>::name; println!("{}", f(&s));
    println!("{:?}", [Sq(5.0)].iter().map(Named2::name).collect::<Vec<_>>());
}