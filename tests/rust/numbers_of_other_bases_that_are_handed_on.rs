use std::fmt;
#[derive(Clone, Copy, PartialEq, Eq)]
struct Flags(u8);
impl fmt::Debug for Flags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Flags({:#010b})", self.0)
    }
}
impl fmt::Binary for Flags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Binary::fmt(&self.0, f)
    }
}
impl fmt::Octal for Flags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Octal::fmt(&self.0, f)
    }
}
impl fmt::UpperExp for Flags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::UpperExp::fmt(&(self.0 as f64), f)
    }
}
struct Table<T>(Vec<T>);
impl<T: fmt::Display> fmt::Display for Table<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[")?;
        for (i, x) in self.0.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            x.fmt(f)?;
        }
        write!(f, "]")
    }
}
impl<T: fmt::LowerHex> fmt::LowerHex for Table<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for x in &self.0 {
            fmt::LowerHex::fmt(x, f)?;
        }
        Ok(())
    }
}
fn main() {
    let a = Flags(0b1011);
    println!(
        "{:?} {:b} {:#b} {:08b} {:o} {:#o} {:>8b}| {:<8b}|",
        a, a, a, a, a, a, a, a
    );
    println!("{:E} {:.2E}", a, a);
    println!(
        "{} {:.2} {:>6} {:+}",
        Table(vec![1.5, 2.25]),
        Table(vec![1.5, 2.25]),
        Table(vec![1.5, 2.25]),
        Table(vec![1.5])
    );
    println!(
        "{:3} {:<3}| {:03}",
        Table(vec![1, 22]),
        Table(vec![1, 22]),
        Table(vec![-1, 22])
    );
    println!(
        "{:x} {:02x} {:#x}",
        Table(vec![1u8, 255]),
        Table(vec![1u8, 255]),
        Table(vec![1u8, 255])
    );
    println!("{:>5} {:*^7}", Table(vec!["ab", "c"]), Table(vec!['x']));
    println!("{:>6} {:6}|", Table(vec![true]), Table(vec![false]));
}
