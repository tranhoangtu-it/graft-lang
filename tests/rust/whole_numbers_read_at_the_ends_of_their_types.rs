// Whole numbers read from text at the least and the greatest value of their types, and one
// step beyond. A type without a sign takes no `-`, also not before a zero, and a `u64` holds
// twice what an `i64` holds in every base.
fn main() {
    let texts = [
        "", "-", "+", "0", "-0", "+0", "-1", "127", "128", "-128", "-129", "255", "256",
        "9223372036854775807", "9223372036854775808", "-9223372036854775808",
        "-9223372036854775809", "18446744073709551615", "18446744073709551616",
    ];
    for s in texts {
        print!("{:?}:", s);
        print!(" {:?}", s.parse::<i8>());
        print!(" {:?}", s.parse::<u8>());
        print!(" {:?}", s.parse::<u32>().is_ok());
        print!(" {:?}", s.parse::<i64>());
        print!(" {:?}", s.parse::<u64>());
        print!(" {:?}", s.parse::<usize>().is_ok());
        println!();
    }
    let digits = [
        ("-0", 16), ("7f", 16), ("80", 16), ("-80", 16), ("-81", 16), ("ff", 16), ("100", 16),
        ("7fffffffffffffff", 16), ("8000000000000000", 16), ("-8000000000000000", 16),
        ("ffffffffffffffff", 16), ("10000000000000000", 16),
        ("1y2p0ij32e8e7", 36), ("1y2p0ij32e8e8", 36), ("3w5e11264sgsf", 36), ("3w5e11264sgsg", 36),
        ("1111111111111111111111111111111111111111111111111111111111111111", 2),
        ("10000000000000000000000000000000000000000000000000000000000000000", 2),
        ("1777777777777777777777", 8), ("2000000000000000000000", 8),
    ];
    for (s, radix) in digits {
        print!("{:?} in base {}:", s, radix);
        print!(" {:?}", i8::from_str_radix(s, radix));
        print!(" {:?}", u8::from_str_radix(s, radix));
        print!(" {:?}", i64::from_str_radix(s, radix));
        print!(" {:?}", u64::from_str_radix(s, radix));
        println!();
    }
}
