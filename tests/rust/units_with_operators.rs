use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign, Not, Rem};
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
struct Meters(f64);
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Seconds(f64);
#[derive(Debug, Clone, Copy, PartialEq)]
struct Speed(f64);
impl Add for Meters { type Output = Self; fn add(self, o: Self) -> Self { Meters(self.0 + o.0) } }
impl Sub for Meters { type Output = Self; fn sub(self, o: Self) -> Self { Self(self.0 - o.0) } }
impl Mul<f64> for Meters { type Output = Self; fn mul(self, k: f64) -> Self { Meters(self.0 * k) } }
impl Mul<Meters> for f64 { type Output = Meters; fn mul(self, m: Meters) -> Meters { Meters(self * m.0) } }
impl Div<Seconds> for Meters { type Output = Speed; fn div(self, t: Seconds) -> Speed { Speed(self.0 / t.0) } }
impl Neg for Meters { type Output = Meters; fn neg(self) -> Meters { Meters(-self.0) } }
impl AddAssign for Meters { fn add_assign(&mut self, o: Meters) { self.0 += o.0; } }
impl SubAssign for Meters { fn sub_assign(&mut self, o: Meters) { self.0 -= o.0; } }
impl std::iter::Sum for Meters { fn sum<I: Iterator<Item = Meters>>(iter: I) -> Meters { iter.fold(Meters(0.0), |a, b| a + b) } }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Vec2 { x: i32, y: i32 }
impl Vec2 { const ZERO: Vec2 = Vec2 { x: 0, y: 0 }; const fn new(x: i32, y: i32) -> Self { Vec2 { x, y } } fn dot(self, o: Vec2) -> i32 { self.x * o.x + self.y * o.y } }
impl Add for Vec2 { type Output = Vec2; fn add(self, rhs: Vec2) -> Vec2 { Vec2::new(self.x + rhs.x, self.y + rhs.y) } }
impl Mul<i32> for Vec2 { type Output = Vec2; fn mul(self, k: i32) -> Vec2 { Vec2::new(self.x * k, self.y * k) } }
impl Mul for Vec2 { type Output = i32; fn mul(self, o: Vec2) -> i32 { self.dot(o) } }
impl Rem<i32> for Vec2 { type Output = Vec2; fn rem(self, k: i32) -> Vec2 { Vec2::new(self.x.rem_euclid(k), self.y.rem_euclid(k)) } }
impl From<(i32, i32)> for Vec2 { fn from((x, y): (i32, i32)) -> Self { Vec2 { x, y } } }
impl Vec2 { fn pair(self) -> (i32, i32) { (self.x, self.y) } }
struct Flags(u8);
impl Not for Flags { type Output = Flags; fn not(self) -> Flags { Flags(!self.0) } }
fn main() {
    let mut d = Meters(100.0) + Meters(20.5) - Meters(0.5);
    d += Meters(1.0); d -= Meters(2.0);
    println!("{:?} {:?} {:?}", d, d * 2.0, 0.5 * d);
    println!("{:?} {:?}", d / Seconds(10.0), -d);
    println!("{}", Meters(1.0) < Meters(2.0));
    let total: Meters = vec![Meters(1.5), Meters(2.5)].into_iter().sum();
    println!("{:?}", total);
    let v = Vec2::new(3, 4) + Vec2::from((1, 1));
    println!("{:?} {} {:?} {:?}", v * 2, v * v, v % 3, Vec2::ZERO);
    let t: (i32, i32) = v.pair();
    println!("{:?}", t);
    let w: Vec2 = (7, 8).into();
    println!("{:?} {}", w, (!Flags(0b1010)).0);
}
