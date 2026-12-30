use std::fmt;
trait Render { fn write_to(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result; fn name(&self) -> &str { "?" } }
struct A; struct B { kids: Vec<Box<dyn Render>> }
impl Render for A { fn write_to(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("A") } }
impl Render for B { fn write_to(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("B(")?; for (i, k) in self.kids.iter().enumerate() { if i != 0 { f.write_str(",")?; } k.write_to(f)?; } f.write_str(")") } fn name(&self) -> &str { "b" } }
impl fmt::Display for dyn Render { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { self.write_to(f) } }
struct Show<'a>(&'a dyn Render);
impl<'a> fmt::Display for Show<'a> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}:", self.0.name())?; self.0.write_to(f) } }
fn main() { let b = B { kids: vec![Box::new(A), Box::new(B { kids: vec![Box::new(A)] })] }; println!("{}", Show(&b)); println!("{}", Show(&A)); let r: Box<dyn Render> = Box::new(b); println!("{}", r); }