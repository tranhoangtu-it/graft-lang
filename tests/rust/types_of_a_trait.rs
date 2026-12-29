trait Shape { type Unit; const SIDES: u32; fn area(&self) -> f64; fn unit(&self) -> Self::Unit; }
struct Sq(f64);
impl Shape for Sq { type Unit = String; const SIDES: u32 = 4; fn area(&self) -> f64 { self.0 * self.0 } fn unit(&self) -> String { "m2".into() } }
fn main() { let s = Sq(2.0); println!("{} {} {}", s.area(), s.unit(), Sq::SIDES); }
