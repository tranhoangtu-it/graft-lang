// The sign before a number that says its kind belongs to the number: `-128i8` is the least
// `i8`, which has no positive. A function called on the number comes first, as in Rust.
fn main() {
    println!("{}", -128i8);
    println!("{}", -128i8 as i32);
    let y = -128i8;
    println!("{} {}", y, y as i32 + 1);
    println!("{}", -128i8 == i8::MIN);
    println!("{}", (-128i8).abs_diff(0));
    println!("{}", (-128i8).saturating_sub(1));
    println!("{}", -32768i16);
    println!("{}", -32768i16 as i32);
    println!("{}", -2147483648i32);
    println!("{}", -2147483648i32 as i64);
    println!("{}", (-2147483648i32).saturating_sub(1));
    println!("{}", (-128i8).min(0));
    println!("{:?}", (-128i8).checked_sub(1));
    println!("{}", -127i8 - 1);
    println!("{}", -1i8.abs());
    println!("{}", -5i32.pow(2));
    println!("{}", -(-128i8 as i16));
    let a: i8 = -128;
    let b = a as i16;
    println!("{}", -b);
    println!("{}", -(a as i32));
    println!("{}", (a as i16).abs());
    println!("{}", -(i32::MIN as i64));
    let z: i8 = -128;
    let w: i32 = -2147483648;
    println!("{} {}", z, w);
    let v = [-128i8, 127i8, -1i8];
    println!("{:?} {:?}", v, v.iter().min());
    println!("{}", 3 - -2i32);
}
