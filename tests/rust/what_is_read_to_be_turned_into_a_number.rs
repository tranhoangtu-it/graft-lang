fn sum<T: Into<i64> + Copy>(all: &[T]) -> i64 { let mut s = 0; for x in all { s += (*x).into(); } s }
fn a(x: impl Into<u64>) -> u64 { x.into() * 2 }
fn b<T>(x: T, y: T) -> i64 where T: Into<i64> { x.into() - y.into() }
struct Money { cents: i64 }
impl Money { fn new(c: impl Into<i64>) -> Self { Money { cents: c.into() } } }
fn main() {
    println!("{}", Money::new("5000000000".parse().unwrap_or(1)).cents);
    println!("{} {}", b(7u8, 9u8), a(4u32));
    println!("{}", b("5000000000".parse().unwrap_or(2), 1));
    println!("{}", sum(&[1i32, 2, 3]));
    let x = "5000000000".parse().unwrap_or(4); let y: i64 = x; println!("{} {}", b(x, 0), y);
    println!("{}", Money::new(5).cents);
}
