// The functions of numbers that few programs need: results that do not fit, bytes, logarithms, and what
// kind of number one with a point is.
use std::num::FpCategory;

fn case_checked_euclid() {
    println!(
        "{:?} {:?} {:?}",
        7i32.checked_div_euclid(-2),
        i32::MIN.checked_div_euclid(-1),
        7i32.checked_rem_euclid(0)
    );
    println!(
        "{:?} {:?}",
        (-7i64).checked_rem_euclid(3),
        7u8.checked_div_euclid(0)
    );
    println!("{:?}", i64::MIN.checked_rem_euclid(-1));
    println!(
        "{:?} {:?}",
        (-7i64).checked_div_euclid(2),
        u64::MAX.checked_div_euclid(3)
    );
}

fn case_checked_logs() {
    println!(
        "{:?} {:?} {:?}",
        0u32.checked_ilog2(),
        8u32.checked_ilog2(),
        1000u32.checked_ilog10()
    );
    println!(
        "{:?} {:?} {:?}",
        (-5i32).checked_ilog10(),
        0u64.checked_ilog10(),
        81u32.checked_ilog(3)
    );
    println!(
        "{} {} {}",
        81u32.ilog(3),
        1000i64.ilog10(),
        u64::MAX.ilog2()
    );
    println!("{:?}", 5u8.checked_ilog(1));
}

fn case_checked_pow2() {
    println!(
        "{:?} {:?} {:?}",
        200u8.checked_next_power_of_two(),
        5u32.checked_next_power_of_two(),
        0u32.checked_next_power_of_two()
    );
    println!(
        "{:?} {:?}",
        u64::MAX.checked_next_power_of_two(),
        (1u64 << 63).checked_next_power_of_two()
    );
    println!("{:?}", (u32::MAX).checked_next_power_of_two());
    println!("{}", 100u16.next_power_of_two());
}

fn case_overflowing() {
    println!(
        "{:?} {:?} {:?}",
        i32::MIN.overflowing_abs(),
        (-5i32).overflowing_abs(),
        i64::MIN.overflowing_abs()
    );
    println!(
        "{:?} {:?} {:?}",
        i32::MIN.overflowing_div(-1),
        7u8.overflowing_div(2),
        i32::MIN.overflowing_rem(-1)
    );
    println!(
        "{:?} {:?} {:?}",
        1u8.overflowing_shl(9),
        128u8.overflowing_shr(7),
        1i64.overflowing_shl(64)
    );
    println!(
        "{:?} {:?}",
        1i32.overflowing_shr(33),
        u64::MAX.overflowing_shr(1)
    );
}

fn case_overflowing_euclid() {
    println!(
        "{:?} {:?}",
        i32::MIN.overflowing_div_euclid(-1),
        (-7i32).overflowing_rem_euclid(3)
    );
    println!("{:?}", 7u32.overflowing_div_euclid(2));
}

fn case_saturating_div() {
    println!(
        "{} {} {}",
        i32::MIN.saturating_div(-1),
        7u8.saturating_div(2),
        i64::MIN.saturating_div(-1)
    );
    println!("{}", (-7i32).saturating_div(2));
}

fn case_wrapping_euclid() {
    println!(
        "{} {} {}",
        i32::MIN.wrapping_div_euclid(-1),
        (-7i32).wrapping_rem_euclid(3),
        (-7i32).wrapping_div_euclid(2)
    );
    println!(
        "{} {}",
        7u8.wrapping_div_euclid(2),
        i64::MIN.wrapping_rem_euclid(-1)
    );
}

fn case_multiples() {
    println!(
        "{} {} {}",
        7u32.next_multiple_of(5),
        10u32.next_multiple_of(5),
        0u8.next_multiple_of(3)
    );
    println!(
        "{} {} {}",
        7u32.div_ceil(2),
        0u32.div_ceil(5),
        u64::MAX.div_ceil(2)
    );
    println!(
        "{:?} {:?}",
        250u8.checked_next_multiple_of(100),
        5u8.checked_next_multiple_of(0)
    );
    println!("{} {}", 6u32.is_multiple_of(3), 5u32.is_multiple_of(0));
}

fn case_isqrt() {
    println!(
        "{} {} {} {}",
        99u32.isqrt(),
        100i32.isqrt(),
        0u8.isqrt(),
        u64::MAX.isqrt()
    );
    println!("{:?} {:?}", (-1i32).checked_isqrt(), 17i32.checked_isqrt());
}

fn case_bytes_be() {
    println!(
        "{:?} {:?} {:?}",
        258i32.to_be_bytes(),
        258u16.to_le_bytes(),
        (-2i64).to_be_bytes()
    );
    println!("{:?}", 7i32.to_ne_bytes());
    println!(
        "{} {} {}",
        u32::from_be_bytes([0, 0, 1, 2]),
        i16::from_le_bytes([255, 255]),
        u64::from_ne_bytes([1, 0, 0, 0, 0, 0, 0, 0])
    );
    println!("{} {}", 1u32.to_be(), u16::from_be(256));
    println!("{:?}", 1u8.to_be_bytes());
}

fn case_bytes_float() {
    println!("{:?} {:?}", 1.0f32.to_be_bytes(), 1.5f64.to_le_bytes());
    println!(
        "{} {}",
        f32::from_be_bytes([63, 128, 0, 0]),
        f64::from_le_bytes(2.25f64.to_le_bytes())
    );
    println!(
        "{:?} {}",
        1.0f32.to_ne_bytes(),
        f64::from_be_bytes([64, 0, 0, 0, 0, 0, 0, 0])
    );
    println!("{} {}", 1.0f64.to_bits(), f32::from_bits(0x40490fdb));
}

fn case_bytes_wide() {
    println!("{:?}", 1u128.to_be_bytes());
    println!("{}", u128::from_le_bytes(5u128.to_le_bytes()));
    println!("{}", i128::from_be_bytes((-3i128).to_be_bytes()));
}

fn case_float_round() {
    println!(
        "{} {} {} {}",
        2.5f64.round_ties_even(),
        3.5f64.round_ties_even(),
        (-0.5f64).round_ties_even(),
        2.4f32.round_ties_even()
    );
    println!(
        "{} {}",
        (-2.5f64).round_ties_even(),
        1e300f64.round_ties_even()
    );
}

fn case_float_signs() {
    println!(
        "{} {} {} {}",
        (-0.0f64).is_sign_negative(),
        0.0f64.is_sign_positive(),
        (-1.5f32).is_sign_negative(),
        f64::NEG_INFINITY.is_sign_positive()
    );
    println!("{}", 1.0f64.copysign(-2.0));
}

fn case_float_class() {
    println!(
        "{:?} {:?} {:?} {:?} {:?}",
        1.0f64.classify(),
        0.0f64.classify(),
        f64::NAN.classify(),
        1e-310f64.classify(),
        f64::INFINITY.classify()
    );
    println!(
        "{} {} {}",
        1.0f64.is_normal(),
        1e-310f64.is_subnormal(),
        0.0f64.is_normal()
    );
    println!("{:?} {}", 1e-40f32.classify(), 1e-40f32.is_subnormal());
}

fn case_float_class_match() {
    match 0.0f64.classify() {
        FpCategory::Zero => println!("zero"),
        FpCategory::Nan => println!("nan"),
        _ => println!("other"),
    }
}

fn case_float_next() {
    println!(
        "{:?} {:?} {:?}",
        1.0f64.next_up(),
        1.0f64.next_down(),
        0.0f64.next_up()
    );
    println!("{:?} {:?}", f64::MAX.next_up(), (-0.0f64).next_down());
    println!("{:?} {:?}", 1.0f32.next_up(), 1.0f32.next_down());
    println!(
        "{:?} {}",
        f64::INFINITY.next_up(),
        f64::NAN.next_up().is_nan()
    );
}

fn case_midpoint() {
    println!(
        "{} {} {}",
        1.0f64.midpoint(4.0),
        0u8.midpoint(255),
        (-1i32).midpoint(2)
    );
    println!(
        "{} {} {}",
        250u8.midpoint(255),
        f64::MAX.midpoint(f64::MAX),
        (-7i32).midpoint(0)
    );
    println!("{}", u64::MAX.midpoint(u64::MAX - 2));
}

fn case_total_cmp() {
    println!(
        "{:?} {:?} {:?}",
        1.0f64.total_cmp(&2.0),
        f64::NAN.total_cmp(&1.0),
        (-0.0f64).total_cmp(&0.0)
    );
    println!("{:?}", 1.0f32.total_cmp(&1.0));
}

fn case_signed_unsigned() {
    println!(
        "{:?} {:?} {}",
        5u32.checked_add_signed(-6),
        5u8.saturating_add_signed(-9),
        5u8.wrapping_add_signed(-6)
    );
    println!(
        "{:?} {} {:?}",
        100i8.checked_add_unsigned(100),
        100i8.saturating_add_unsigned(100),
        (-100i8).checked_sub_unsigned(50)
    );
    println!(
        "{} {}",
        100i8.wrapping_add_unsigned(100),
        (-1i32).cast_unsigned()
    );
    println!("{:?}", 5usize.checked_add_signed(-1));
}

fn case_saturating_misc() {
    println!(
        "{} {} {}",
        i32::MIN.saturating_neg(),
        i8::MIN.saturating_abs(),
        200u8.saturating_add(100)
    );
    println!(
        "{} {}",
        i64::MAX.saturating_add(1),
        i64::MIN.saturating_sub(1)
    );
    println!("{:?} {:?}", 5i32.checked_neg(), i32::MIN.checked_neg());
    println!("{}", 2i32.saturating_pow(40));
}

fn case_bits() {
    println!(
        "{} {} {} {}",
        0b1011u8.count_ones(),
        1u32.leading_zeros(),
        8u32.trailing_zeros(),
        5u8.count_zeros()
    );
    println!("{} {}", 1u8.rotate_left(9), 0x12345678u32.swap_bytes());
    println!("{} {}", 1u8.reverse_bits(), (-1i32).leading_ones());
    println!("{} {}", u8::BITS, i32::BITS);
}

fn case_unbounded() {
    println!("{} {}", 1u32.unbounded_shl(40), 255u8.unbounded_shr(9));
    println!("{} {}", (-8i32).unbounded_shr(40), 1i32.unbounded_shl(3));
}

fn case_float_misc() {
    println!(
        "{} {} {}",
        7.5f64.rem_euclid(2.0),
        (-7.5f64).div_euclid(2.0),
        3.7f64.trunc()
    );
    println!("{:?} {}", 2.0f64.sqrt(), (-2.5f64).abs());
    println!("{:?}", 1.5f64.sin_cos());
    println!("{} {}", 2f64.powi(-2), 9f64.powf(0.5));
    println!("{} {}", 5.0f64.max(f64::NAN), f64::NAN.min(1.0));
    println!("{} {}", 1e10f64 as i32, -1.5f64 as u8);
}

fn case_abs_diff() {
    println!(
        "{} {} {}",
        5u8.abs_diff(250),
        (-100i8).abs_diff(100),
        i32::MIN.abs_diff(i32::MAX)
    );
    println!("{}", i64::MIN.abs_diff(i64::MAX));
}

fn case_strict_ops() {
    println!("{} {}", 5i32.signum(), (-5i32).signum());
    println!("{} {}", 5i32.is_positive(), (-5i32).is_negative());
    println!("{}", 2i32.pow(10));
    println!("{}", 10i32.rem_euclid(-3));
}

fn case_as_consts() {
    println!("{} {} {}", i32::MAX, u64::MAX, i8::MIN);
    println!("{:?} {:?} {:?}", f64::EPSILON, f64::MIN_POSITIVE, f32::MAX);
    println!("{:?} {:?}", std::f64::consts::TAU, std::f64::consts::SQRT_2);
    println!(
        "{:?} {:?} {:?}",
        std::f64::consts::LN_2,
        std::f64::consts::FRAC_PI_2,
        f64::NAN
    );
    println!("{:?}", std::f64::consts::LN_10);
}

fn case_bit_width() {
    println!("{} {}", 5u32.bit_width(), 0u8.bit_width());
}

fn main() {
    case_checked_euclid();
    case_checked_logs();
    case_checked_pow2();
    case_overflowing();
    case_overflowing_euclid();
    case_saturating_div();
    case_wrapping_euclid();
    case_multiples();
    case_isqrt();
    case_bytes_be();
    case_bytes_float();
    case_bytes_wide();
    case_float_round();
    case_float_signs();
    case_float_class();
    case_float_class_match();
    case_float_next();
    case_midpoint();
    case_total_cmp();
    case_signed_unsigned();
    case_saturating_misc();
    case_bits();
    case_unbounded();
    case_float_misc();
    case_abs_diff();
    case_strict_ops();
    case_as_consts();
    case_bit_width();
}
