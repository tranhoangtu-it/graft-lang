use std::fmt;
struct Hex(u32); struct Pair { a: i32, b: i32 }
fn hex(f: &mut fmt::Formatter<'_>, n: u32, wide: usize) -> fmt::Result { f.write_fmt(format_args!("{:0w$x}", n, w = wide)) }
impl fmt::Display for Hex { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("0x")?; hex(f, self.0, 4) } }
impl fmt::Debug for Pair { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { show(f, self.a, self.b) } }
impl fmt::Display for Pair { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { let r = show(f, self.b, self.a); r } }
fn show(f: &mut fmt::Formatter<'_>, a: i32, b: i32) -> fmt::Result { write!(f, "<")?; inner(f, a)?; f.write_str("|")?; inner(f, b)?; write!(f, ">") }
fn inner(f: &mut fmt::Formatter<'_>, a: i32) -> fmt::Result { if a < 0 { return write!(f, "minus {}", -a); } match a { 0 => f.write_str("zero"), n if n > 9 => { write!(f, "big ")?; write!(f, "{n}") } n => write!(f, "{n}") } }
fn main() { println!("{} {:?} {}", Hex(255), Pair { a: -1, b: 0 }, Pair { a: 12, b: 3 }); }