use std::fmt;
struct Big {
    neg: bool,
    digits: String,
}
impl fmt::Display for Big {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(!self.neg, "", &self.digits)
    }
}
struct Hex(u32);
impl fmt::LowerHex for Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = format!("{:x}", self.0);
        f.pad_integral(true, "0x", &s)
    }
}
struct P(f64, f64);
impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(p) = f.precision() {
            write!(f, "({:.*}, {:.*})", p, self.0, p, self.1)
        } else {
            write!(f, "({}, {})", self.0, self.1)
        }
    }
}
fn main() {
    let a = Big {
        neg: false,
        digits: "12345".into(),
    };
    let b = Big {
        neg: true,
        digits: "77".into(),
    };
    println!(
        "[{}] [{:>8}] [{:<8}] [{:^8}] [{:08}] [{:+}] [{:*^9}]",
        a, a, a, a, a, a, a
    );
    println!(
        "[{}] [{:>8}] [{:<8}] [{:^8}] [{:08}] [{:+}] [{:*^9}]",
        b, b, b, b, b, b, b
    );
    println!(
        "[{:x}] [{:#x}] [{:#010x}] [{:>10x}]",
        Hex(255),
        Hex(255),
        Hex(255),
        Hex(255)
    );
    println!("{} {:.2}", P(1.0, 2.5), P(1.0, 2.555));
}
