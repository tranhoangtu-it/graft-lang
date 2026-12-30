use std::cmp;
fn abs(x: i32) -> i32 { x + 1000 }
fn pow(x: i32, n: u32) -> i32 { x + n as i32 + 1000 }
fn max(a: i32, b: i32) -> i32 { a + b + 1000 }
fn min(a: i32, b: i32) -> i32 { a + b + 2000 }
fn clamp(x: i32, lo: i32, hi: i32) -> i32 { x + lo + hi + 3000 }
fn signum(x: i32) -> i32 { x + 4000 }
fn sqrt(x: f64) -> f64 { x + 5000.0 }
fn floor(x: f64) -> f64 { x + 6000.0 }
fn round(x: f64) -> f64 { x + 7000.0 }
fn swap(a: &mut i32, b: &mut i32) { *a += 100; *b += 100; }
fn replace(a: &mut i32, b: i32) -> i32 { *a + b + 8000 }
fn count_ones(x: u32) -> u32 { x + 9000 }
fn rem_euclid(a: i32, b: i32) -> i32 { a + b + 10000 }
fn main() {
    println!("{} {}", abs(-3), (-3i32).abs());
    println!("{} {} {}", pow(2, 3), 2i32.pow(3), i32::pow(2, 3));
    println!("{} {} {} {} {}", max(1, 2), 1.max(2), cmp::max(1, 2), std::cmp::max(1, 2), i32::max(1, 2));
    println!("{} {} {} {}", min(1, 2), 1.min(2), cmp::min(1, 2), i32::min(1, 2));
    println!("{} {}", clamp(5, 0, 3), 5.clamp(0, 3));
    println!("{} {}", signum(-9), (-9i32).signum());
    println!("{} {} {}", sqrt(16.0), 16.0f64.sqrt(), f64::sqrt(16.0));
    println!("{} {} {} {}", floor(2.5), 2.5f64.floor(), round(2.5), 2.5f64.round());
    let (mut a, mut b) = (1, 2);
    swap(&mut a, &mut b);
    println!("{} {}", a, b);
    std::mem::swap(&mut a, &mut b);
    println!("{} {}", a, b);
    let old = std::mem::replace(&mut a, 7);
    let r = replace(&mut a, 1);
    println!("{} {} {}", old, a, r);
    println!("{} {}", count_ones(7), 7u32.count_ones());
    println!("{} {}", rem_euclid(-7, 3), (-7i32).rem_euclid(3));
    let fold = [3, 9, 4].iter().copied().fold(0, i32::max);
    let folded = [3, 9, 4].iter().copied().fold(0, cmp::max);
    println!("{} {}", fold, folded);
}
