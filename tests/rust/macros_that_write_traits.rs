use std::ops::{Add, Mul, Sub};
use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq)]
struct V2 { x: f64, y: f64 }
macro_rules! impl_bin {
    ($($tr:ident :: $m:ident => $op:tt),+ $(,)?) => { $(
        impl $tr for V2 { type Output = V2; fn $m(self, o: V2) -> V2 { V2 { x: self.x $op o.x, y: self.y $op o.y } } }
    )+ };
}
impl_bin! { Add::add => +, Sub::sub => -, Mul::mul => * }
trait Describe { fn describe(&self) -> String; }
macro_rules! describe_all { ($($t:ty),*) => { $(impl Describe for $t { fn describe(&self) -> String { format!("{}: {}", stringify!($t), self) } })* }; }
describe_all!(i32, f64, String, bool);
trait HasMax { const M: Self; fn bits() -> u32; }
macro_rules! has_max { ($($t:ty),* $(,)?) => { $(impl HasMax for $t { const M: Self = <$t>::MAX; fn bits() -> u32 { <$t>::BITS } })* }; }
has_max!(u8, i16, i32, u64,);
macro_rules! newtype {
    ($(#[$m:meta])* $v:vis struct $n:ident($t:ty);) => { $(#[$m])* $v struct $n($t);
        impl fmt::Display for $n { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}({})", stringify!($n), self.0) } }
        impl From<$t> for $n { fn from(v: $t) -> Self { $n(v) } } };
}
newtype! { /// Meters
    #[derive(Debug, Clone, Copy)] pub struct Meters(f64); }
newtype! { struct Id(u32); }
fn main() {
    let a = V2 { x: 1.0, y: 2.0 }; let b = V2 { x: 3.0, y: 5.0 };
    println!("{:?} {:?} {:?}", a + b, b - a, a * b);
    println!("{} {} {} {}", 1i32.describe(), 2.5f64.describe(), "x".to_string().describe(), true.describe());
    println!("{} {} {} {}", <u8 as HasMax>::M, <i16 as HasMax>::M, <i32 as HasMax>::bits(), <u64 as HasMax>::bits());
    println!("{} {}", Meters(1.5), Id::from(3));
}
