// All operations on numbers of 128 bits. The test compiles this file as a part of itself, and Graft
// compiles it as a program, so both have to say the same.

fn random(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

/// A number with any count of bits, so that short ones come as often as long ones.
fn number(seed: &mut u64) -> u128 {
    let whole = (random(seed) as u128) << 64 | random(seed) as u128;
    whole >> (random(seed) % 128)
}

fn unsigned(out: &mut String, a: u128, b: u128) {
    let n = (b % 128) as u32;
    out.push_str(&format!("u {} {}: ", a, b));
    out.push_str(&format!("{} {} {} ", a.wrapping_add(b), a.wrapping_sub(b), a.wrapping_mul(b)));
    if b != 0 {
        out.push_str(&format!("{} {} {} ", a / b, a % b, a.rem_euclid(b)));
    }
    out.push_str(&format!("{} {} {} {} ", a & b, a | b, a ^ b, !a));
    out.push_str(&format!("{} {} {} {} ", a << n, a >> n, a.rotate_left(n), a.rotate_right(n)));
    out.push_str(&format!("{} {} {} {} {} {} ", a < b, a <= b, a > b, a >= b, a == b, a != b));
    out.push_str(&format!("{:?} {:?} {:?} ", a.checked_add(b), a.checked_sub(b), a.checked_mul(b)));
    out.push_str(&format!("{:?} {:?} ", a.checked_div(b), a.checked_rem(b)));
    out.push_str(&format!("{} {} {} ", a.saturating_add(b), a.saturating_sub(b), a.saturating_mul(b)));
    out.push_str(&format!("{:?} {:?} {:?} ", a.overflowing_add(b), a.overflowing_sub(b), a.overflowing_mul(b)));
    out.push_str(&format!("{} {:?} {} ", a.wrapping_pow(n), a.checked_pow(n % 9), a.saturating_pow(n % 9)));
    out.push_str(&format!("{} {} {} {:?} ", a.abs_diff(b), a.min(b), a.max(b), a.cmp(&b)));
    out.push_str(&format!("{} {}\n", a.wrapping_shl(n + 128), a.wrapping_shr(n + 128)));
}

fn signed(out: &mut String, a: i128, b: i128) {
    let n = (b as u128 % 128) as u32;
    out.push_str(&format!("i {} {}: ", a, b));
    out.push_str(&format!("{} {} {} ", a.wrapping_add(b), a.wrapping_sub(b), a.wrapping_mul(b)));
    if b != 0 {
        out.push_str(&format!("{} {} ", a.wrapping_div(b), a.wrapping_rem(b)));
        if a != i128::MIN || b != -1 {
            out.push_str(&format!("{} {} ", a.rem_euclid(b), a.div_euclid(b)));
        }
    }
    out.push_str(&format!("{} {} {} {} ", a & b, a | b, a ^ b, !a));
    out.push_str(&format!("{} {} {} {} ", a << n, a >> n, a.rotate_left(n), a.rotate_right(n)));
    out.push_str(&format!("{} {} {} {} {} {} ", a < b, a <= b, a > b, a >= b, a == b, a != b));
    out.push_str(&format!("{:?} {:?} {:?} ", a.checked_add(b), a.checked_sub(b), a.checked_mul(b)));
    out.push_str(&format!("{:?} {:?} {:?} ", a.checked_div(b), a.checked_rem(b), a.checked_neg()));
    out.push_str(&format!("{} {} {} ", a.saturating_add(b), a.saturating_sub(b), a.saturating_mul(b)));
    out.push_str(&format!("{:?} {:?} {:?} ", a.overflowing_add(b), a.overflowing_sub(b), a.overflowing_mul(b)));
    out.push_str(&format!("{} {:?} {} ", a.wrapping_pow(n), a.checked_pow(n % 9), a.saturating_pow(n % 9)));
    out.push_str(&format!("{} {} {} {:?} ", a.abs_diff(b), a.min(b), a.max(b), a.cmp(&b)));
    out.push_str(&format!("{} {} {}\n", a.wrapping_neg(), a.signum(), a.unsigned_abs()));
}

fn alone(out: &mut String, a: u128) {
    let i = a as i128;
    out.push_str(&format!("one {}: ", a));
    out.push_str(&format!("{} {} {} ", a.count_ones(), a.count_zeros(), a.is_power_of_two()));
    out.push_str(&format!("{} {} {} {} ", a.leading_zeros(), a.trailing_zeros(), a.leading_ones(), a.trailing_ones()));
    out.push_str(&format!("{} {} {} ", i.count_ones(), i.leading_zeros(), i.trailing_zeros()));
    out.push_str(&format!("{:x} {:X} {:b} {:o} {:#x} ", a, a, a, a, a));
    out.push_str(&format!("{:x} {:b} {:o} {:#b} ", i, i, i, i));
    out.push_str(&format!("[{:>42}] [{:<42}] [{:^42}] [{:042}] [{:*^42}] ", a, a, a, a, a));
    out.push_str(&format!("[{:>42}] [{:<42}] [{:042}] [{:+}] [{:?}] [{:#034x}] ", i, i, i, i, i, a));
    out.push_str(&format!("{} {} {} {} ", a as u64, a as i64, a as u32, a as i32));
    out.push_str(&format!("{} {} {} {} ", a as u16, a as i16, a as u8, a as i8));
    out.push_str(&format!("{:?} {:?} {:?} {:?} ", a as f64, i as f64, a as f32, i as f32));
    out.push_str(&format!("{} {} ", (a as f64) as u128, (i as f64) as i128));
    out.push_str(&format!("{} {} ", (a as u64) as u128, (a as i64) as i128));
    out.push_str(&format!("{} {} ", (a as i32) as i128, (a as i8) as u128));
    out.push_str(&format!("{:?} {:?} ", a.to_le_bytes(), i.to_be_bytes()));
    out.push_str(&format!("{} {} ", u128::from_le_bytes(a.to_be_bytes()), i128::from_be_bytes(i.to_le_bytes())));
    out.push_str(&format!("{} {} ", a.swap_bytes(), a.reverse_bits()));
    out.push_str(&format!("{} {:?} {:?} ", a.isqrt(), a.to_string().parse::<u128>(), i.to_string().parse::<i128>()));
    out.push_str(&format!("{:?} {:?} ", u64::try_from(a), i64::try_from(i)));
    out.push_str(&format!("{:?} {:?} ", u8::try_from(i), i8::try_from(i)));
    out.push_str(&format!("{:?} {:?} ", i128::try_from(a), u128::try_from(i)));
    if a != 0 {
        out.push_str(&format!("{} {}\n", a.ilog2(), a.ilog10()));
    } else {
        out.push_str("\n");
    }
}

pub fn report() -> String {
    let mut out = String::new();
    let edges: Vec<u128> = vec![
        0,
        1,
        2,
        3,
        10,
        63,
        64,
        127,
        128,
        0xffff_ffff,
        0x7fff_ffff_ffff_ffff,
        0x8000_0000_0000_0000,
        0xffff_ffff_ffff_ffff,
        1 << 64,
        (1 << 64) + 1,
        10_000_000_000_000_000_000,
        100000000000000000000000000000000000000,
        (1 << 127) - 1,
        1 << 127,
        (1 << 127) + 1,
        u128::MAX - 1,
        u128::MAX,
    ];
    for a in &edges {
        alone(&mut out, *a);
        for b in &edges {
            unsigned(&mut out, *a, *b);
            signed(&mut out, *a as i128, *b as i128);
        }
    }
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..1200 {
        let (a, b) = (number(&mut seed), number(&mut seed));
        alone(&mut out, a);
        unsigned(&mut out, a, b);
        signed(&mut out, a as i128, b as i128);
        signed(&mut out, (a as i128).wrapping_neg(), b as i128);
    }
    out
}
