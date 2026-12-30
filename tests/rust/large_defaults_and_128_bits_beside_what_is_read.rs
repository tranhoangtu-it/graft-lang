fn big(s: &str) -> i128 { s.parse().unwrap_or(-170141183460469231731687303715884105728) }
fn main() {
    let a: i128 = "x".parse().unwrap_or(170141183460469231731687303715884105727); println!("{}", a);
    println!("{} {}", big("7"), big("-"));
    let b: i128 = "-5".parse().unwrap_or(18446744073709551615); println!("{}", b);
    let c: u128 = "-5".parse().unwrap_or(18446744073709551615); println!("{}", c);
    let d: u128 = "-5".parse().unwrap_or(340282366920938463463374607431768211455); println!("{}", d);
    let e: i128 = 5i64.try_into().unwrap_or(170141183460469231731687303715884105727); println!("{}", e);
    let f: u64 = "-5".parse().unwrap_or(18446744073709551615); println!("{}", f);
    let g: Option<i128> = Some("-5".parse().unwrap_or(18446744073709551616)); println!("{:?}", g);
    let x: u128 = 5; println!("{}", x + "7".parse().unwrap_or(0)); println!("{}", x * "7".parse().unwrap_or(18446744073709551615));
    let y: i128 = -5; println!("{} {}", y - "7".parse().unwrap_or(0), y / 2i32.try_into().unwrap_or(1));
    let z = "0xff"; println!("{}", i128::from_str_radix(&z[2..], 16).unwrap_or(18446744073709551615));
    println!("{}", "9".parse().unwrap_or(3) + y);
}
