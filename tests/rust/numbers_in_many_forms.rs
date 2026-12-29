fn main() {
    println!("{} {} {}", -7 / 2, -7 % 2, (-7i32).rem_euclid(2)); println!("{} {}", (-7i32).div_euclid(2), 7i32.pow(3));
    println!("{} {} {} {}", 300i32 as u8, -1i32 as u32, -1i64 as usize, 3.99f64 as i32); println!("{} {} {}", f64::NAN as i32, 1e20 as i32, -5.5f64 as u8);
    println!("{} {} {}", 'a' as u32, 97u8 as char, (b'a' + 2) as char); println!("{:?} {:?} {:?}", 5u8.checked_sub(6), 250u8.checked_add(5), i32::MAX.checked_mul(2));
    println!("{} {} {}", 5u8.saturating_sub(6), 250u8.wrapping_add(10), i32::MAX.wrapping_add(1)); println!("{:?} {:?}", 200u8.overflowing_add(100), 5i32.overflowing_sub(6));
    println!("{} {} {}", 1u32.leading_zeros(), 12u8.trailing_zeros(), 0xFFu16.count_ones()); println!("{} {}", u8::MAX, i16::MIN);
    println!("{:.3} {:.0} {:.0} {}", 2.0f64.sqrt(), 2.5, 3.5, 1.0 / 3.0); println!("{} {} {} {}", 1e21, 1e-7, 123456789.0, 0.1 + 0.2);
    println!("{} {} {}", f64::MAX, f64::MIN_POSITIVE, f64::INFINITY); println!("{:?} {:?} {:?}", 1.0, 1e16, 1.5e-10);
    println!("{} {} {} {}", 2.5f64.round(), -2.5f64.round(), 2.4f64.ceil(), -2.4f64.floor()); println!("{} {}", 7.0f64.rem_euclid(3.0), -7.5 % 2.0);
    println!("{:?} {:?}", "12".parse::<u8>(), "-1".parse::<u8>().is_err()); println!("{:?} {:?}", "1e3".parse::<f64>(), " 1".parse::<i32>().is_err());
    println!("{:?} {}", 1.5f64.partial_cmp(&2.0), 2.0f64.max(f64::NAN)); println!("{:08.3}|{:+}|{:#x}|{:#010b}|{:#o}", -3.14159, 5, 255, 5, 8);
    println!("{} {}", i64::MAX, u64::MAX); println!("{} {}", 10i32.signum(), (-2.5f64).abs()); println!("{} {}", 17 & 5 | 8 ^ 3, !5); println!("{} {}", 1 << 10, -16 >> 2);
    println!("{:.2} {:.2} {:.2}", 1.005, 2.675, 0.125); println!("{} {}", 100000000.0f32, 16777217.0f32); println!("{:?} {:?}", 9.0f64.sqrt() as usize, 10f64.powi(-2)); println!("{} {}", (0.1f64 + 0.7) * 10.0, ((0.1f64 + 0.7) * 10.0) as i32);
    let avg = [1, 2, 4].iter().sum::<i32>() as f64 / 3.0; println!("{avg:.4} {avg:>10.2}|{avg:<10.2}|{avg:^10.2}|"); println!("{}", u32::from_str_radix("ff", 16).unwrap() + u32::from(7u8) + u32::try_from(5i64).unwrap());
}
