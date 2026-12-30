use std::fmt;
struct M { x: f64, id: u32, tag: &'static str }
impl fmt::Debug for M { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.debug_struct("M").field("x", &format_args!("{:.2}", self.x)).field("id", &format_args!("{:#06x}", self.id)).field("tag", &self.tag).finish() } }
struct Color(u8, u8, u8); impl fmt::Debug for Color { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "#{:02x}{:02x}{:02X}", self.0, self.1, self.2) } }
struct Name(&'static str); impl fmt::Debug for Name { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_tuple(self.0).field(&1).finish() } }
#[derive(Debug)] struct S { m: M, c: Color, l: Vec<Color> }
fn main() { let s = S { m: M { x: 1.0, id: 255, tag: "t" }, c: Color(1, 2, 255), l: vec![Color(0, 0, 0)] }; println!("{:?}", s); println!("{:#?}", s); println!("{:?} {}", Name("N"), format_args!("{}-{}", 1, 2)); }
