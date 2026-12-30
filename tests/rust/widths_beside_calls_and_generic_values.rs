use std::collections::HashMap;
use std::fmt::Display;
use std::time::{Duration, Instant};
fn show<T: Display>(x: T) -> String { format!("{x:.2}|{x:>8}|{:.1}", x) }
fn show2(x: impl Display) -> String { format!("a: {x:.2}") }
struct Own(f64);
impl Display for Own { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { match f.precision() { Some(p) => write!(f, "<{:.*}>", p, self.0), None => write!(f, "<{}>", self.0) } } }
fn main() {
    println!("[{:>10}] [{:>10}] [{:<12}] [{:>4}] [{:>4}] [{:>4}]", "a\n".escape_default(), '\n'.escape_unicode(), 'x'.escape_default(), 'a'.to_uppercase(), 'B'.to_lowercase(), "a".to_uppercase());
    println!("[{:>10}] [{:>4}]", "a\n".escape_default().to_string(), 'a'.to_uppercase().to_string());
    println!("[{1:>10}] [{0:>4}] [{0}]", 'a'.to_uppercase(), 'b'.escape_unicode());
    let w = 7; println!("[{:>w$}] [{:>1$}]", 'a'.to_uppercase(), 9);
    println!("{} {} {}", show(1.23456), show("abc"), show(7));
    println!("{} {} {}", show2(2.0f32), show2("xyz"), show2(Own(1.005)));
    println!("[{:10?}] [{:<10?}] [{:>10?}] [{:^10?}] [{:10.1?}] [{:12?}]", Duration::from_millis(5), Duration::from_micros(5), Duration::from_nanos(5), Duration::from_secs(5), Duration::from_millis(1234), vec![Duration::from_millis(5), Duration::from_secs(1)]);
    println!("{:?} {:?} {:?}", Duration::from_millis(1500).mul_f32(0.1), Duration::from_secs(4).div_f32(0.7), Duration::from_millis(100).mul_f32(1.5));
    let mut h: HashMap<&str, Duration> = HashMap::new();
    *h.entry("x").or_default() += Duration::from_secs(1); *h.entry("x").or_insert(Duration::ZERO) += Duration::from_millis(20); *h.get_mut("x").unwrap() *= 2; *h.get_mut("x").unwrap() -= Duration::from_millis(1); println!("{:?}", h["x"]);
    let mut v = vec![Duration::ZERO; 3]; v[1] += Duration::from_secs(3); v[1] /= 2; println!("{:?} {:?}", v, v.iter().sum::<Duration>());
    let mut total = Duration::ZERO; total += v[1]; total -= Duration::from_millis(500); total *= 3; println!("{:?}", total);
    struct T { all: Duration, last: Instant } let mut t = T { all: Duration::ZERO, last: Instant::now() }; t.all += Duration::from_secs(2); t.last += Duration::from_secs(1); println!("{:?} {}", t.all, t.last > Instant::now());
}
