// Traits that give numbers functions by names which these have by themselves in Rust. After a
// dot `x.sin()` of an `f64` is the one it has by itself, so a trait can hand on to it.
trait Float: Copy {
    fn sin(self) -> Self;
    fn cos(self) -> Self;
    fn tan(self) -> Self;
    fn asin(self) -> Self;
    fn acos(self) -> Self;
    fn atan(self) -> Self;
    fn sinh(self) -> Self;
    fn cosh(self) -> Self;
    fn tanh(self) -> Self;
    fn asinh(self) -> Self;
    fn acosh(self) -> Self;
    fn atanh(self) -> Self;
    fn exp(self) -> Self;
    fn exp_m1(self) -> Self;
    fn ln(self) -> Self;
    fn ln_1p(self) -> Self;
    fn log2(self) -> Self;
    fn log10(self) -> Self;
    fn sqrt(self) -> Self;
    fn cbrt(self) -> Self;
    fn floor(self) -> Self;
    fn ceil(self) -> Self;
    fn round(self) -> Self;
    fn trunc(self) -> Self;
    fn fract(self) -> Self;
    fn abs(self) -> Self;
    fn signum(self) -> Self;
    fn recip(self) -> Self;
    fn to_degrees(self) -> Self;
    fn to_radians(self) -> Self;
    fn atan2(self, other: Self) -> Self;
    fn log(self, other: Self) -> Self;
    fn hypot(self, other: Self) -> Self;
    fn min(self, other: Self) -> Self;
    fn max(self, other: Self) -> Self;
    fn rem_euclid(self, other: Self) -> Self;
    fn powf(self, other: Self) -> Self;
    fn is_nan(self) -> bool;
    fn is_finite(self) -> bool;
    fn is_infinite(self) -> bool;
    fn powi(self, n: i32) -> Self;
    fn mul_add(self, a: Self, b: Self) -> Self;
    fn clamp(self, a: Self, b: Self) -> Self;
}
impl Float for f64 {
    fn sin(self) -> f64 { self.sin() }
    fn cos(self) -> f64 { self.cos() }
    fn tan(self) -> f64 { self.tan() }
    fn asin(self) -> f64 { self.asin() }
    fn acos(self) -> f64 { self.acos() }
    fn atan(self) -> f64 { self.atan() }
    fn sinh(self) -> f64 { self.sinh() }
    fn cosh(self) -> f64 { self.cosh() }
    fn tanh(self) -> f64 { self.tanh() }
    fn asinh(self) -> f64 { self.asinh() }
    fn acosh(self) -> f64 { self.acosh() }
    fn atanh(self) -> f64 { self.atanh() }
    fn exp(self) -> f64 { self.exp() }
    fn exp_m1(self) -> f64 { self.exp_m1() }
    fn ln(self) -> f64 { self.ln() }
    fn ln_1p(self) -> f64 { self.ln_1p() }
    fn log2(self) -> f64 { self.log2() }
    fn log10(self) -> f64 { self.log10() }
    fn sqrt(self) -> f64 { self.sqrt() }
    fn cbrt(self) -> f64 { self.cbrt() }
    fn floor(self) -> f64 { self.floor() }
    fn ceil(self) -> f64 { self.ceil() }
    fn round(self) -> f64 { self.round() }
    fn trunc(self) -> f64 { self.trunc() }
    fn fract(self) -> f64 { self.fract() }
    fn abs(self) -> f64 { self.abs() }
    fn signum(self) -> f64 { self.signum() }
    fn recip(self) -> f64 { self.recip() }
    fn to_degrees(self) -> f64 { self.to_degrees() }
    fn to_radians(self) -> f64 { self.to_radians() }
    fn atan2(self, other: f64) -> f64 { self.atan2(other) }
    fn log(self, other: f64) -> f64 { self.log(other) }
    fn hypot(self, other: f64) -> f64 { self.hypot(other) }
    fn min(self, other: f64) -> f64 { self.min(other) }
    fn max(self, other: f64) -> f64 { self.max(other) }
    fn rem_euclid(self, other: f64) -> f64 { self.rem_euclid(other) }
    fn powf(self, other: f64) -> f64 { self.powf(other) }
    fn is_nan(self) -> bool { self.is_nan() }
    fn is_finite(self) -> bool { self.is_finite() }
    fn is_infinite(self) -> bool { self.is_infinite() }
    fn powi(self, n: i32) -> f64 { self.powi(n) }
    fn mul_add(self, a: f64, b: f64) -> f64 { self.mul_add(a, b) }
    fn clamp(self, a: f64, b: f64) -> f64 { self.clamp(a, b) }
}
impl Float for f32 {
    fn sin(self) -> f32 { self.sin() }
    fn cos(self) -> f32 { self.cos() }
    fn tan(self) -> f32 { self.tan() }
    fn asin(self) -> f32 { self.asin() }
    fn acos(self) -> f32 { self.acos() }
    fn atan(self) -> f32 { self.atan() }
    fn sinh(self) -> f32 { self.sinh() }
    fn cosh(self) -> f32 { self.cosh() }
    fn tanh(self) -> f32 { self.tanh() }
    fn asinh(self) -> f32 { self.asinh() }
    fn acosh(self) -> f32 { self.acosh() }
    fn atanh(self) -> f32 { self.atanh() }
    fn exp(self) -> f32 { self.exp() }
    fn exp_m1(self) -> f32 { self.exp_m1() }
    fn ln(self) -> f32 { self.ln() }
    fn ln_1p(self) -> f32 { self.ln_1p() }
    fn log2(self) -> f32 { self.log2() }
    fn log10(self) -> f32 { self.log10() }
    fn sqrt(self) -> f32 { self.sqrt() }
    fn cbrt(self) -> f32 { self.cbrt() }
    fn floor(self) -> f32 { self.floor() }
    fn ceil(self) -> f32 { self.ceil() }
    fn round(self) -> f32 { self.round() }
    fn trunc(self) -> f32 { self.trunc() }
    fn fract(self) -> f32 { self.fract() }
    fn abs(self) -> f32 { self.abs() }
    fn signum(self) -> f32 { self.signum() }
    fn recip(self) -> f32 { self.recip() }
    fn to_degrees(self) -> f32 { self.to_degrees() }
    fn to_radians(self) -> f32 { self.to_radians() }
    fn atan2(self, other: f32) -> f32 { self.atan2(other) }
    fn log(self, other: f32) -> f32 { self.log(other) }
    fn hypot(self, other: f32) -> f32 { self.hypot(other) }
    fn min(self, other: f32) -> f32 { self.min(other) }
    fn max(self, other: f32) -> f32 { self.max(other) }
    fn rem_euclid(self, other: f32) -> f32 { self.rem_euclid(other) }
    fn powf(self, other: f32) -> f32 { self.powf(other) }
    fn is_nan(self) -> bool { self.is_nan() }
    fn is_finite(self) -> bool { self.is_finite() }
    fn is_infinite(self) -> bool { self.is_infinite() }
    fn powi(self, n: i32) -> f32 { self.powi(n) }
    fn mul_add(self, a: f32, b: f32) -> f32 { self.mul_add(a, b) }
    fn clamp(self, a: f32, b: f32) -> f32 { self.clamp(a, b) }
}
fn all<T: Float + std::fmt::Debug>(x: T, y: T) {
    println!("sin {:.3?}", x.sin());
    println!("cos {:.3?}", x.cos());
    println!("tan {:.3?}", x.tan());
    println!("asin {:.3?}", x.asin());
    println!("acos {:.3?}", x.acos());
    println!("atan {:.3?}", x.atan());
    println!("sinh {:.3?}", x.sinh());
    println!("cosh {:.3?}", x.cosh());
    println!("tanh {:.3?}", x.tanh());
    println!("asinh {:.3?}", x.asinh());
    println!("acosh {:.3?}", y.acosh());
    println!("atanh {:.3?}", x.atanh());
    println!("exp {:.3?}", x.exp());
    println!("exp_m1 {:.3?}", x.exp_m1());
    println!("ln {:.3?}", x.ln());
    println!("ln_1p {:.3?}", x.ln_1p());
    println!("log2 {:.3?}", x.log2());
    println!("log10 {:.3?}", x.log10());
    println!("sqrt {:.3?}", x.sqrt());
    println!("cbrt {:.3?}", x.cbrt());
    println!("floor {:.3?}", x.floor());
    println!("ceil {:.3?}", x.ceil());
    println!("round {:.3?}", x.round());
    println!("trunc {:.3?}", x.trunc());
    println!("fract {:.3?}", x.fract());
    println!("abs {:.3?}", x.abs());
    println!("signum {:.3?}", x.signum());
    println!("recip {:.3?}", x.recip());
    println!("to_degrees {:.3?}", x.to_degrees());
    println!("to_radians {:.3?}", x.to_radians());
    println!("atan2 {:.3?}", x.atan2(y));
    println!("log {:.3?}", x.log(y));
    println!("hypot {:.3?}", x.hypot(y));
    println!("min {:.3?}", x.min(y));
    println!("max {:.3?}", x.max(y));
    println!("rem_euclid {:.3?}", x.rem_euclid(y));
    println!("powf {:.3?}", x.powf(y));
    println!("is_nan {}", x.is_nan());
    println!("is_finite {}", x.is_finite());
    println!("is_infinite {}", x.is_infinite());
    println!("powi {:.3?} mul_add {:.3?} clamp {:?}", x.powi(3), x.mul_add(y, y), x.clamp(y, y));
}

// Whole numbers, characters and truth values have functions by themselves as well.
trait Whole: Copy {
    fn abs(self) -> Self;
    fn pow(self, n: u32) -> Self;
    fn signum(self) -> Self;
    fn count_ones(self) -> u32;
    fn is_prime(self) -> bool;
}
impl Whole for i64 {
    fn abs(self) -> i64 { self.abs() }
    fn pow(self, n: u32) -> i64 { self.pow(n) }
    fn signum(self) -> i64 { self.signum() }
    fn count_ones(self) -> u32 { self.count_ones() }
    fn is_prime(self) -> bool { false }
}
impl Whole for i32 {
    fn abs(self) -> i32 { self.abs() }
    fn pow(self, n: u32) -> i32 { self.pow(n) }
    fn signum(self) -> i32 { self.signum() }
    fn count_ones(self) -> u32 { self.count_ones() }
    fn is_prime(self) -> bool { true }
}
fn whole<T: Whole + std::fmt::Display>(x: T) {
    println!("{} {} {} {} {}", x.abs(), x.pow(3), x.signum(), x.count_ones(), x.is_prime());
}

trait Size: Copy {
    fn is_power_of_two(self) -> bool;
    fn next_power_of_two(self) -> Self;
    fn wrapping_add(self, more: Self) -> Self;
}
impl Size for usize {
    fn is_power_of_two(self) -> bool { self.is_power_of_two() }
    fn next_power_of_two(self) -> usize { self.next_power_of_two() }
    fn wrapping_add(self, more: usize) -> usize { self.wrapping_add(more) }
}
impl Size for u32 {
    fn is_power_of_two(self) -> bool { self.is_power_of_two() }
    fn next_power_of_two(self) -> u32 { self.next_power_of_two() }
    fn wrapping_add(self, more: u32) -> u32 { self.wrapping_add(more) }
}
fn size<T: Size + std::fmt::Display>(x: T) {
    println!("{} {} {}", x.is_power_of_two(), x.next_power_of_two(), x.wrapping_add(x));
}

trait Letter {
    fn is_alphabetic(self) -> bool;
    fn is_ascii_digit(&self) -> bool;
    fn is_vowel(&self) -> bool;
}
impl Letter for char {
    fn is_alphabetic(self) -> bool { self.is_alphabetic() }
    fn is_ascii_digit(&self) -> bool { self.is_ascii_digit() }
    fn is_vowel(&self) -> bool { "aeiou".contains(*self) }
}
fn letter<T: Letter + Copy>(c: T) {
    println!("{} {} {}", c.is_alphabetic(), c.is_ascii_digit(), c.is_vowel());
}

trait Truth {
    fn then_some(self, x: i32) -> Option<i32>;
}
impl Truth for bool {
    fn then_some(self, x: i32) -> Option<i32> { self.then_some(x) }
}
fn truth<T: Truth>(x: T) -> Option<i32> { x.then_some(4) }

// A star makes a number of a look at one, also in a program with values that lead to others.
trait Looks {
    fn isqrt(&self) -> String;
}
impl Looks for u64 {
    fn isqrt(&self) -> String { format!("a look at {}", *self) }
}
fn looked_at(x: &u64) -> String { x.isqrt() }
fn by_itself(x: &u64) -> u64 { (*x).isqrt() + *x }
fn held(x: &std::sync::Mutex<u64>) -> u64 { let n = x.lock().unwrap(); (*n).isqrt() + n.isqrt() }

fn main() {
    println!("{} {} {}", looked_at(&49), by_itself(&49), held(&std::sync::Mutex::new(49)));
    all(0.5_f64, 2.5);
    all(0.5_f32, 2.5);
    let (long, short): (i64, i32) = (-3, -3);
    whole(long);
    whole(short);
    size(8_usize);
    size(9_u32);
    letter('a');
    letter('5');
    println!("{:?} {:?}", truth(true), truth(false));
}
