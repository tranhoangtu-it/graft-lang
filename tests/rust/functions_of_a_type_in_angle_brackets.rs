// `<u8>::f` is a function Rust has for the type, and `<u8 as Trait>::f` the one of the trait.
use std::convert::TryFrom;

trait Doubled {
    fn try_from(x: i32) -> i32;
    fn from_it(x: i32) -> i32;
    fn show(&self) -> String;
}

impl Doubled for u8 {
    fn try_from(x: i32) -> i32 {
        x * 2
    }
    fn from_it(x: i32) -> i32 {
        x * 3
    }
    fn show(&self) -> String {
        format!("u8 {self}")
    }
}

fn main() {
    println!("{} {} {}", <u8 as Doubled>::try_from(300), <u8 as Doubled>::from_it(300), <u8 as Doubled>::show(&7));
    println!("{:?} {:?}", <u8 as TryFrom<i32>>::try_from(300).is_err(), <i8 as TryFrom<u8>>::try_from(127));
    println!("{} {} {}", <u8>::MAX, <i16>::MIN, <u32>::BITS);
    println!("{:?} {:?}", <u8>::from_str_radix("300", 10).is_err(), <i64>::from_str_radix("-ff", 16));
    println!("{} {:?}", <u8>::wrapping_add(200, 100), <u8>::checked_add(200, 100));
    println!("{}", <u32>::from_be_bytes([0, 0, 1, 2]));
    println!("{} {}", <u64 as From<u8>>::from(9), <i64 as From<i32>>::from("3000000000".parse().unwrap_or(4)));
}
