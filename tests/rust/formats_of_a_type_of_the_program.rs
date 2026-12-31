use std::fmt;
#[derive(Clone, Copy)]
struct Rgb(u8, u8, u8);
impl fmt::LowerHex for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}
impl fmt::UpperHex for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }
}
impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            write!(f, "#{:x}", self)
        } else {
            write!(f, "rgb({}, {}, {})", self.0, self.1, self.2)
        }
    }
}
struct Bits(u8);
impl fmt::Binary for Bits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Binary::fmt(&self.0, f)
    }
}
impl fmt::Octal for Bits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:o}", self.0)
    }
}
struct Sci(f64);
impl fmt::LowerExp for Sci {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:e}!", self.0)
    }
}
fn show<T: fmt::Binary + fmt::LowerHex + fmt::Octal + fmt::UpperHex>(x: T) -> String {
    format!("{:b} {:x} {:o} {:X} {:#x} {:08b}", x, x, x, x, x, x)
}
fn main() {
    let c = Rgb(255, 128, 0);
    println!("{:x} {:X} {} {:#}", c, c, c, c);
    println!("{:b} {:o}", Bits(5), Bits(64));
    println!("{:08b} {:#b}", Bits(5), Bits(5));
    println!("{:e}", Sci(1500.0));
    println!("{}", show(42u8));
    println!("{}", show(300i32));
}
