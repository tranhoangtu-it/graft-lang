use std::fmt::{self, Display};
struct Money(i64);
impl Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = format!("${}.{:02}", self.0 / 100, self.0 % 100);
        f.pad(&s)
    }
}
struct Name(String);
impl Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
struct Num(f64);
impl Display for Num {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
struct Id(i32);
impl Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
struct Pair(Name, Id);
impl Display for Pair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)?;
        write!(f, "/")?;
        self.1.fmt(f)
    }
}
struct Digest([u8; 4]);
impl fmt::LowerHex for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            f.write_str("0x")?;
        }
        for b in &self.0 {
            write!(f, "{:02x}", b)?;
        }
        Ok(())
    }
}
impl fmt::UpperHex for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0.iter() {
            write!(f, "{:02X}", b)?;
        }
        Ok(())
    }
}
impl Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::LowerHex::fmt(self, f)
    }
}
struct Mask(u16);
impl fmt::Binary for Mask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Binary::fmt(&self.0, f)
    }
}
impl fmt::LowerHex for Mask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let v = self.0;
        fmt::LowerHex::fmt(&v, f)
    }
}
fn hex<T: fmt::LowerHex>(t: &T) -> String {
    format!("{:x}|{:#x}|{:08x}", t, t, t)
}
fn main() {
    println!(
        "[{:>10}] [{:<10}] [{:^10}] [{:*>9}]",
        Money(1234),
        Money(5),
        Money(99999),
        Money(1)
    );
    println!(
        "[{:>6}] [{:<6}] [{:.2}] [{:-^7}] [{}]",
        Name("abc".into()),
        Name("abc".into()),
        Name("abc".into()),
        Name("abc".into()),
        Name("z".into())
    );
    println!(
        "[{:>8.2}] [{:+}] [{:08.1}] [{}] [{:<8}]",
        Num(3.14159),
        Num(2.0),
        Num(-2.55),
        Num(0.1),
        Num(1.5)
    );
    println!(
        "[{:5}] [{:<5}] [{:05}] [{:+}] [{:^5}]",
        Id(42),
        Id(42),
        Id(-42),
        Id(42),
        Id(7)
    );
    println!(
        "[{:4}] [{}]",
        Pair(Name("n".into()), Id(1)),
        Pair(Name("n".into()), Id(1))
    );
    let d = Digest([0xde, 0xad, 1, 2]);
    println!("{:x} {:#x} {:X} {}", d, d, d, d);
    println!(
        "{:b} {:#b} {:020b} {:x} {:>6x}",
        Mask(5),
        Mask(5),
        Mask(5),
        Mask(255),
        Mask(255)
    );
    println!("{} {}", hex(&Mask(77)), hex(&255u8));
    println!("{:e} {:E}", 1234.5f64, 0.00012f64);
}
