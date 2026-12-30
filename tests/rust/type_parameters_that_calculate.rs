use std::fmt::Debug;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub};
trait Scalar:
    Copy + Debug + PartialOrd + Default + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self>
{
    const HALF: Self;
    fn one() -> Self;
}
impl Scalar for f32 {
    const HALF: f32 = 0.5;
    fn one() -> f32 {
        1.0
    }
}
impl Scalar for f64 {
    const HALF: f64 = 0.5;
    fn one() -> f64 {
        1.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
struct Fx(i64);
impl Add for Fx {
    type Output = Fx;
    fn add(self, o: Fx) -> Fx {
        Fx(self.0 + o.0)
    }
}
impl Sub for Fx {
    type Output = Fx;
    fn sub(self, o: Fx) -> Fx {
        Fx(self.0 - o.0)
    }
}
impl Mul for Fx {
    type Output = Fx;
    fn mul(self, o: Fx) -> Fx {
        Fx(self.0 * o.0 / 100)
    }
}
impl Neg for Fx {
    type Output = Fx;
    fn neg(self) -> Fx {
        Fx(-self.0)
    }
}
impl AddAssign for Fx {
    fn add_assign(&mut self, o: Fx) {
        self.0 += o.0;
    }
}
impl Sum for Fx {
    fn sum<I: Iterator<Item = Fx>>(iter: I) -> Fx {
        iter.fold(Fx(0), |a, b| a + b)
    }
}
impl Scalar for Fx {
    const HALF: Fx = Fx(50);
    fn one() -> Fx {
        Fx(100)
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct V2<T> {
    x: T,
    y: T,
}
impl<T: Add<Output = T>> Add for V2<T> {
    type Output = V2<T>;
    fn add(self, o: V2<T>) -> V2<T> {
        V2 {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }
}
impl<T: Mul<Output = T> + Copy> Mul<T> for V2<T> {
    type Output = V2<T>;
    fn mul(self, k: T) -> V2<T> {
        V2 {
            x: self.x * k,
            y: self.y * k,
        }
    }
}
impl<T: Neg<Output = T>> Neg for V2<T> {
    type Output = Self;
    fn neg(self) -> Self {
        V2 {
            x: -self.x,
            y: -self.y,
        }
    }
}
impl<T: Copy + Add<Output = T> + Mul<Output = T>> V2<T> {
    fn dot(self, o: Self) -> T {
        self.x * o.x + self.y * o.y
    }
}
fn poly<T: Scalar>(c: &[T], x: T) -> T {
    let mut acc = T::default();
    for &k in c.iter().rev() {
        acc = acc * x + k;
    }
    acc
}
fn total<T>(v: &[T]) -> T
where
    T: Copy + Sum<T>,
{
    v.iter().copied().sum()
}
fn grow<T: AddAssign + Copy>(v: &mut [T], by: T) {
    for x in v.iter_mut() {
        *x += by;
    }
}
fn accumulate<T: Copy + Default + AddAssign>(v: &[T]) -> Vec<T> {
    let mut s = T::default();
    v.iter()
        .map(|&x| {
            s += x;
            s
        })
        .collect()
}
fn mean<T: Copy + Into<f64>>(v: &[T]) -> f64 {
    let s: f64 = v.iter().map(|&x| x.into()).sum();
    s / v.len() as f64
}
fn half<T: Div<Output = T> + From<u8>>(x: T) -> T {
    x / T::from(2)
}
impl From<u8> for Fx {
    fn from(n: u8) -> Fx {
        Fx(n as i64 * 100)
    }
}
impl Div for Fx {
    type Output = Fx;
    fn div(self, o: Fx) -> Fx {
        Fx(self.0 * 100 / o.0)
    }
}
fn lerp<T: Scalar>(a: T, b: T) -> T {
    a + (b - a) * T::HALF
}
#[derive(Debug, Clone, PartialEq, Default)]
struct Big {
    digits: Vec<u32>,
}
impl Add for Big {
    type Output = Big;
    fn add(self, o: Big) -> Big {
        let n = self.digits.len().max(o.digits.len());
        Big {
            digits: (0..n)
                .map(|i| {
                    self.digits.get(i).copied().unwrap_or(0) + o.digits.get(i).copied().unwrap_or(0)
                })
                .collect(),
        }
    }
}
fn twice<T: Add<Output = T> + Clone>(x: &T) -> T {
    x.clone() + x.clone()
}
fn add_all<T: Add<Output = T> + Clone + Default>(v: &[T]) -> T {
    v.iter().cloned().fold(T::default(), |a, b| a + b)
}
fn main() {
    println!(
        "{:?} {:?} {:?}",
        poly(&[1.0, 2.0, 3.0], 2.0),
        poly(&[Fx(100), Fx(200)], Fx(150)),
        poly(&[1.5f32, 0.25], 2.0)
    );
    println!(
        "{:?} {:?}",
        V2 { x: 1, y: 2 } + V2 { x: 3, y: 4 },
        (V2 {
            x: Fx(100),
            y: Fx(200)
        } * Fx(50)
            + V2 { x: Fx(1), y: Fx(2) })
        .dot(V2 {
            x: Fx(100),
            y: Fx(300)
        })
    );
    println!(
        "{:?} {:?}",
        -V2 { x: 1.5, y: -2.0 },
        -V2 { x: Fx(3), y: Fx(4) }
    );
    println!(
        "{:?} {} {}",
        total(&[Fx(5), Fx(6)]),
        total(&[1, 2, 3]),
        total(&[0.5, 0.25])
    );
    let mut a = [1, 2, 3];
    grow(&mut a, 10);
    let mut b = vec![Fx(1), Fx(2)];
    grow(&mut b, Fx(7));
    println!("{:?} {:?}", a, b);
    println!(
        "{:?} {:?}",
        accumulate(&[1, 2, 3]),
        accumulate(&[Fx(1), Fx(2), Fx(3)])
    );
    println!("{}", mean(&[1u8, 2, 4]));
    println!("{} {}", half(9i32), half(9.0f64));
    println!("{:?}", half(Fx(500)));
    println!(
        "{:?} {:?} {:?}",
        lerp(1.0, 2.0),
        lerp(Fx(100), Fx(300)),
        Fx::one()
    );
    let big = Big {
        digits: vec![1, 2, 3],
    };
    println!(
        "{:?} {:?} {:?}",
        twice(&big),
        add_all(&[big.clone(), Big { digits: vec![5] }, big.clone()]),
        big
    );
}
