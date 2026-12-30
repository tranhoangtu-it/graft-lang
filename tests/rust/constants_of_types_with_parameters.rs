use std::marker::PhantomData;
use std::ops::{Add, Mul};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
struct Fixed<const FRAC: u32>(i32);
impl<const FRAC: u32> Fixed<FRAC> {
    const SCALE: i32 = 1 << FRAC;
    const ONE: Self = Fixed(Self::SCALE);
    const HALF: Self = Self(Self::SCALE / 2);
    const NAME: &'static str = "fixed";
    fn from_int(n: i32) -> Self {
        Fixed(n * Self::SCALE)
    }
    fn to_f64(self) -> f64 {
        self.0 as f64 / Self::SCALE as f64
    }
}
impl<const F: u32> Add for Fixed<F> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Fixed(self.0 + o.0)
    }
}
impl<const F: u32> Mul for Fixed<F> {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Fixed(((self.0 as i64 * o.0 as i64) >> F) as i32)
    }
}
type Q8 = Fixed<8>;
struct Stack<T> {
    items: Vec<T>,
}
impl<T> Stack<T> {
    const EMPTY: Stack<T> = Stack { items: Vec::new() };
    const CAP: usize = 4;
    fn full(&self) -> bool {
        self.items.len() >= Self::CAP
    }
}
trait Unit {
    const NAME: &'static str;
    const TO_BASE: f64;
}
struct Km;
struct Mile;
impl Unit for Km {
    const NAME: &'static str = "km";
    const TO_BASE: f64 = 1000.0;
}
impl Unit for Mile {
    const NAME: &'static str = "mi";
    const TO_BASE: f64 = 1609.344;
}
struct Length<U> {
    value: f64,
    _u: PhantomData<U>,
}
impl<U: Unit> Length<U> {
    const ZERO: Length<U> = Length {
        value: 0.0,
        _u: PhantomData,
    };
    const FACTOR: f64 = U::TO_BASE * 2.0;
    fn show(&self) -> String {
        format!("{}{} ({})", self.value, U::NAME, Self::FACTOR)
    }
}
const fn square(n: u64) -> u64 {
    n * n
}
const A: u64 = square(12);
const B: u64 = A + 1;
const LIST: [u64; 3] = [A, B, 7];
fn main() {
    println!("{} {} {:?}", Fixed::<4>::SCALE, Q8::SCALE, Q8::ONE);
    println!(
        "{} {}",
        Fixed::<16>::HALF.to_f64(),
        (Q8::from_int(3) * Q8::HALF + Q8::ONE).to_f64()
    );
    println!("{} {}", Fixed::<2>::NAME, Q8::ONE.0);
    let mut s: Stack<i32> = Stack::EMPTY;
    let t = Stack::<String>::EMPTY;
    for i in 0..5 {
        s.items.push(i);
    }
    println!(
        "{} {} {} {}",
        s.full(),
        Stack::<i32>::CAP,
        t.items.len(),
        Stack::<i32>::EMPTY.items.len()
    );
    println!(
        "{} {}",
        Length::<Km>::ZERO.show(),
        Length::<Mile>::ZERO.show()
    );
    println!("{} {} {:?}", A, B, LIST);
}
