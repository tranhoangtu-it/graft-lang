// What is read beside the result of a function of the library is of the kind Rust has there.
use std::time::Duration;

fn main() {
    let far = "3000000000";
    let (a, b, x, y): (i32, i32, i32, i8) = (3, 9, 7, -100);
    println!("{}", (a - b).abs() <= far.parse().unwrap_or(5));
    println!("{}", x.rem_euclid(5) + far.parse().unwrap_or(3));
    println!("{}", x.div_euclid(5) + far.parse().unwrap_or(3));
    println!("{}", y.abs() + "300".parse().unwrap_or(12));
    println!("{}", y.signum() + "300".parse().unwrap_or(12));
    println!("{}", 9u8.isqrt() + "300".parse().unwrap_or(12));
    println!("{}", y.wrapping_abs() + "300".parse().unwrap_or(12));
    println!("{:?}", y.checked_abs().map(|n| n + "300".parse().unwrap_or(12)));
    println!("{:?}", y.checked_neg() == Some("300".parse().unwrap_or(100)));
    println!("{}", 2u8.saturating_pow(3) + "300".parse().unwrap_or(12));
    println!("{}", 2i16.pow(3) + "40000".parse().unwrap_or(12));
    println!("{}", y.unsigned_abs() + "-1".parse().unwrap_or(12));
    println!("{}", 5u8.abs_diff(3) + "300".parse().unwrap_or(3));
    println!("{}", (-100i8).abs_diff(100) - "-1".parse().unwrap_or(3));
    println!("{}", 5i32.abs_diff(-3) > "-1".parse().unwrap_or(9));
    println!("{}", u8::abs_diff(5, 3) + "300".parse().unwrap_or(3));

    let n = "-5".parse().unwrap_or(3);
    println!("{}", 7u8.count_ones() + n);
    let m = "-5".parse().unwrap_or(3);
    println!("{}", '7'.to_digit(10).unwrap() + m);
    let k = "-5".parse().unwrap_or(2);
    println!("{}", 8u32.trailing_zeros() > k);
    println!("{}", 12u8.leading_zeros() > "-5".parse().unwrap_or(9));
    println!("{}", 12i64.count_zeros() == "-5".parse().unwrap_or(62));
    println!("{}", 1000u64.ilog2() + "-5".parse().unwrap_or(1));
    println!("{}", 1000i64.ilog10() + "-5".parse().unwrap_or(1));
    println!("{:?}", 'x'.to_digit(10).unwrap_or("-5".parse().unwrap_or(1)));

    let shift = "300".parse().unwrap_or(3);
    let moved: String = "ab".bytes().map(|b| (b + shift) as char).collect();
    println!("{moved}");
    let looked = "300".parse().unwrap_or(98);
    println!("{:?}", "ab".bytes().position(|b| b == looked));
    println!("{}", "abc".as_bytes()[0] ^ "300".parse().unwrap_or(1));
    let kept: Vec<u8> = "AB".bytes().map(|b| b ^ "300".parse().unwrap_or(1)).collect();
    println!("{kept:?} {:?}", "a".bytes().next().unwrap_or("300".parse().unwrap_or(1)));

    let n = "300".parse().unwrap_or(3);
    let v: Vec<u8> = (0..n).collect();
    let m = "300".parse().unwrap_or(3);
    let s: u8 = (1..=m).sum();
    let r: Vec<u8> = (0.."300".parse().unwrap_or(3)).rev().map(|x| x + 1).collect();
    println!("{v:?} {s} {r:?}");
    println!("{}", "abc".len() + "-1".parse().unwrap_or(4));
    println!("{}", Duration::from_millis(5000).as_secs() + "-1".parse().unwrap_or(4));
}
