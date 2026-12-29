use std::collections::*;
use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq)]
enum Color { Red, Green }
#[derive(Debug, Clone)]
struct P { x: f64, y: f64, name: String, c: Color }
struct Shown(i32);
impl fmt::Display for Shown {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "<{}>", self.0) }
}
struct Padded(i32);
impl fmt::Display for Padded {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.pad(&format!("<{}>", self.0)) }
}
fn main() {
    let v = vec![1.0, 2.345, -0.5];
    println!("{:.2?}", v);
    println!("{:?}", v);
    println!("{:6.1?}|", v);
    println!("{:5?}|", vec![1, 22, 333]);
    println!("{:02x?}", [1u8, 200, 15]);
    println!("{:.1?}", (1.25, "a", 3));
    println!("{:.1?}", Some(2.55));
    println!("{:<8?}|", Color::Red);
    println!("{:>8?}|", "ab");
    println!("{:>8?}|", 'c');
    println!("{:>8?}|", 1.5);
    println!("{:>8?}|", 7);
    println!("{:>8?}|", true);
    println!("{:>8?}|", Some(3));
    println!("{:>12?}|", P { x: 1.0, y: 2.0, name: "n".into(), c: Color::Green });
    println!("{:.1?}|", P { x: 1.0, y: 2.0, name: "n".into(), c: Color::Green });


    println!("[{:>8}] [{:<8}] [{:^8}]", Shown(5).to_string(), Shown(6).to_string(), "x");
    println!("{:.3}", "abcdef");
    println!("[{:>6.3}]", "abcdef");
    println!("[{:8.3}] [{:<8.3}] [{:+.1}] [{:08.2}]", 3.14159, 2.0, 1.0, -3.14159);
    println!("[{:e}] [{:e}]", 1234.5, 0.00012);
    println!("[{:5}] [{:<5}] [{:^5}] [{:05}] [{:+}] [{:#x}] [{:#010b}]", 42, 42, 42, -42, 42, 255, 5);
    println!("[{:5}] [{:<5}] [{:>5}]", true, 'x', "é");
    println!("{:?} {:?}", f64::NAN, 1.0 / 0.0);
    println!("{:?} {:?} {} {}", 1e21, 1.5e-7, 1e21, 1.5e-7);
    println!("{:?} {} {:?}", 1e16, 1e16, 0.1 + 0.2);
    println!("{:?}", "tab\t nl\n q\" b\\ é \u{1} '");
    println!("{:?} {:?} {:?}", '\'', '"', '\n');
    println!("{}", vec!["a", "b"].concat());
    println!("{0}-{0}-{1} {name}", 1, 2, name = "z");
    let w = 7; let p = 2;
    println!("[{:w$.p$}] [{:>1$}] [{:.*}]", 1.23456, 8, 3, 9.87654321);
    println!("[{:>width$}]", "r", width = 4);
    println!("{{}} {{{}}}", 1);
    println!("{:?}", BTreeMap::from([(1, "a"), (2, "b")]));
    println!("{:5}|{:<5}|{:^5}|", 1.5, 1.5, 1.5);
    println!("{}", 1.0);
    println!("{}", 100000000.0f64);
    println!("{} {}", f64::MAX, f64::MIN_POSITIVE);
    println!("{} {}", 0.1f32, 1.0f32 / 3.0);
    println!("{}", -0.0);
}
