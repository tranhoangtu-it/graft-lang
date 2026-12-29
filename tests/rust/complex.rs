use std::fmt;
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    const I: Complex = Complex { re: 0.0, im: 1.0 };

    fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    fn norm_sqr(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.re + o.re, self.im + o.im)
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.re - o.re, self.im - o.im)
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
}

impl Neg for Complex {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.re, -self.im)
    }
}

impl fmt::Display for Complex {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let sign = if self.im < 0.0 { '-' } else { '+' };
        write!(f, "{:.2}{}{:.2}i", self.re, sign, self.im.abs())
    }
}

fn escape_time(c: Complex, max: usize) -> usize {
    std::iter::successors(Some(Complex::default()), |&z| Some(z * z + c))
        .take(max)
        .take_while(|z| z.norm_sqr() <= 4.0)
        .count()
}

fn main() {
    let a = Complex::new(3.0, 2.0);
    let b = Complex::new(1.0, -4.0);
    println!("a = {a}, b = {b}");
    println!("a+b = {}  a-b = {}  a*b = {}", a + b, a - b, a * b);
    println!("-a = {}, i^2 = {}", -a, Complex::I * Complex::I);
    assert!(Complex::I * Complex::I == -Complex::new(1.0, 0.0));

    let shades = [' ', '.', ':', '-', '=', '+', '*', '#', '@'];
    let max = 40;
    for row in 0..15 {
        let line: String = (0..48)
            .map(|col| {
                let c = Complex::new(
                    -2.1 + f64::from(col) * 2.8 / 47.0,
                    1.2 - f64::from(row) * 2.4 / 14.0,
                );
                let n = escape_time(c, max);
                shades[(n * (shades.len() - 1)) / max]
            })
            .collect();
        println!("|{line}|");
    }
}
