use std::convert::TryFrom;
use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}
impl From<(u8, u8, u8)> for Rgb {
    fn from(t: (u8, u8, u8)) -> Self {
        Rgb {
            r: t.0,
            g: t.1,
            b: t.2,
        }
    }
}
impl From<u32> for Rgb {
    fn from(n: u32) -> Self {
        Rgb {
            r: (n >> 16) as u8,
            g: (n >> 8) as u8,
            b: n as u8,
        }
    }
}
impl From<Rgb> for u32 {
    fn from(c: Rgb) -> u32 {
        ((c.r as u32) << 16) | ((c.g as u32) << 8) | c.b as u32
    }
}
impl From<Rgb> for String {
    fn from(c: Rgb) -> String {
        format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
    }
}
fn main() {
    let a = Rgb::from((1, 2, 3));
    let b: Rgb = 0xff8000.into();
    println!("{:?} {:?}", a, b);
    println!("{}", u32::from(b));
    let n: u32 = a.into();
    println!("{}", n);
    println!("{}", String::from(b));
    let s: String = a.into();
    println!("{}", s);
}
