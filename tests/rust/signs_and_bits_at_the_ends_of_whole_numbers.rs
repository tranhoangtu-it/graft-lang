// The functions of one whole number at the least and the greatest value of every type.
// A `-` stands where Rust ends the program.
fn main() {
    of_i8();
    of_i16();
    of_i32();
    of_i64();
    of_isize();
    of_u8();
    of_u16();
    of_u32();
    of_u64();
    of_usize();
}

fn of_i8() {
    let ends: [i8; 7] = [i8::MIN, i8::MIN + 1, -1, 0, 1, i8::MAX - 1, i8::MAX];
    print!("i8 is:");
    for a in ends { print!(" {}", a); }
    println!();
    print!("i8 count_ones:");
    for a in ends { print!(" {}", a.count_ones()); }
    println!();
    print!("i8 count_zeros:");
    for a in ends { print!(" {}", a.count_zeros()); }
    println!();
    print!("i8 leading_zeros:");
    for a in ends { print!(" {}", a.leading_zeros()); }
    println!();
    print!("i8 trailing_zeros:");
    for a in ends { print!(" {}", a.trailing_zeros()); }
    println!();
    print!("i8 leading_ones:");
    for a in ends { print!(" {}", a.leading_ones()); }
    println!();
    print!("i8 trailing_ones:");
    for a in ends { print!(" {}", a.trailing_ones()); }
    println!();
    print!("i8 swap_bytes:");
    for a in ends { print!(" {}", a.swap_bytes()); }
    println!();
    print!("i8 reverse_bits:");
    for a in ends { print!(" {}", a.reverse_bits()); }
    println!();
    print!("i8 wrapping_neg:");
    for a in ends { print!(" {}", a.wrapping_neg()); }
    println!();
    print!("i8 checked_neg:");
    for a in ends { print!(" {:?}", a.checked_neg()); }
    println!();
    print!("i8 overflowing_neg:");
    for a in ends { print!(" {:?}", a.overflowing_neg()); }
    println!();
    print!("i8 abs:");
    for a in ends { if a != i8::MIN { print!(" {}", a.abs()); } else { print!(" -"); } }
    println!();
    print!("i8 signum:");
    for a in ends { print!(" {}", a.signum()); }
    println!();
    print!("i8 is_positive:");
    for a in ends { print!(" {}", a.is_positive()); }
    println!();
    print!("i8 is_negative:");
    for a in ends { print!(" {}", a.is_negative()); }
    println!();
    print!("i8 wrapping_abs:");
    for a in ends { print!(" {}", a.wrapping_abs()); }
    println!();
    print!("i8 saturating_abs:");
    for a in ends { print!(" {}", a.saturating_abs()); }
    println!();
    print!("i8 saturating_neg:");
    for a in ends { print!(" {}", a.saturating_neg()); }
    println!();
    print!("i8 unsigned_abs:");
    for a in ends { print!(" {}", a.unsigned_abs()); }
    println!();
    print!("i8 checked_abs:");
    for a in ends { print!(" {:?}", a.checked_abs()); }
    println!();
    print!("i8 isqrt:");
    for a in ends { if a >= 0 { print!(" {}", a.isqrt()); } else { print!(" -"); } }
    println!();
    print!("i8 ilog2:");
    for a in ends { if a > 0 { print!(" {}", a.ilog2()); } else { print!(" -"); } }
    println!();
    print!("i8 ilog10:");
    for a in ends { if a > 0 { print!(" {}", a.ilog10()); } else { print!(" -"); } }
    println!();
}

fn of_i16() {
    let ends: [i16; 7] = [i16::MIN, i16::MIN + 1, -1, 0, 1, i16::MAX - 1, i16::MAX];
    print!("i16 is:");
    for a in ends { print!(" {}", a); }
    println!();
    print!("i16 count_ones:");
    for a in ends { print!(" {}", a.count_ones()); }
    println!();
    print!("i16 count_zeros:");
    for a in ends { print!(" {}", a.count_zeros()); }
    println!();
    print!("i16 leading_zeros:");
    for a in ends { print!(" {}", a.leading_zeros()); }
    println!();
    print!("i16 trailing_zeros:");
    for a in ends { print!(" {}", a.trailing_zeros()); }
    println!();
    print!("i16 leading_ones:");
    for a in ends { print!(" {}", a.leading_ones()); }
    println!();
    print!("i16 trailing_ones:");
    for a in ends { print!(" {}", a.trailing_ones()); }
    println!();
    print!("i16 swap_bytes:");
    for a in ends { print!(" {}", a.swap_bytes()); }
    println!();
    print!("i16 reverse_bits:");
    for a in ends { print!(" {}", a.reverse_bits()); }
    println!();
    print!("i16 wrapping_neg:");
    for a in ends { print!(" {}", a.wrapping_neg()); }
    println!();
    print!("i16 checked_neg:");
    for a in ends { print!(" {:?}", a.checked_neg()); }
    println!();
    print!("i16 overflowing_neg:");
    for a in ends { print!(" {:?}", a.overflowing_neg()); }
    println!();
    print!("i16 abs:");
    for a in ends { if a != i16::MIN { print!(" {}", a.abs()); } else { print!(" -"); } }
    println!();
    print!("i16 signum:");
    for a in ends { print!(" {}", a.signum()); }
    println!();
    print!("i16 is_positive:");
    for a in ends { print!(" {}", a.is_positive()); }
    println!();
    print!("i16 is_negative:");
    for a in ends { print!(" {}", a.is_negative()); }
    println!();
    print!("i16 wrapping_abs:");
    for a in ends { print!(" {}", a.wrapping_abs()); }
    println!();
    print!("i16 saturating_abs:");
    for a in ends { print!(" {}", a.saturating_abs()); }
    println!();
    print!("i16 saturating_neg:");
    for a in ends { print!(" {}", a.saturating_neg()); }
    println!();
    print!("i16 unsigned_abs:");
    for a in ends { print!(" {}", a.unsigned_abs()); }
    println!();
    print!("i16 checked_abs:");
    for a in ends { print!(" {:?}", a.checked_abs()); }
    println!();
    print!("i16 isqrt:");
    for a in ends { if a >= 0 { print!(" {}", a.isqrt()); } else { print!(" -"); } }
    println!();
    print!("i16 ilog2:");
    for a in ends { if a > 0 { print!(" {}", a.ilog2()); } else { print!(" -"); } }
    println!();
    print!("i16 ilog10:");
    for a in ends { if a > 0 { print!(" {}", a.ilog10()); } else { print!(" -"); } }
    println!();
}

fn of_i32() {
    let ends: [i32; 7] = [i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX];
    print!("i32 is:");
    for a in ends { print!(" {}", a); }
    println!();
    print!("i32 count_ones:");
    for a in ends { print!(" {}", a.count_ones()); }
    println!();
    print!("i32 count_zeros:");
    for a in ends { print!(" {}", a.count_zeros()); }
    println!();
    print!("i32 leading_zeros:");
    for a in ends { print!(" {}", a.leading_zeros()); }
    println!();
    print!("i32 trailing_zeros:");
    for a in ends { print!(" {}", a.trailing_zeros()); }
    println!();
    print!("i32 leading_ones:");
    for a in ends { print!(" {}", a.leading_ones()); }
    println!();
    print!("i32 trailing_ones:");
    for a in ends { print!(" {}", a.trailing_ones()); }
    println!();
    print!("i32 swap_bytes:");
    for a in ends { print!(" {}", a.swap_bytes()); }
    println!();
    print!("i32 reverse_bits:");
    for a in ends { print!(" {}", a.reverse_bits()); }
    println!();
    print!("i32 wrapping_neg:");
    for a in ends { print!(" {}", a.wrapping_neg()); }
    println!();
    print!("i32 checked_neg:");
    for a in ends { print!(" {:?}", a.checked_neg()); }
    println!();
    print!("i32 overflowing_neg:");
    for a in ends { print!(" {:?}", a.overflowing_neg()); }
    println!();
    print!("i32 abs:");
    for a in ends { if a != i32::MIN { print!(" {}", a.abs()); } else { print!(" -"); } }
    println!();
    print!("i32 signum:");
    for a in ends { print!(" {}", a.signum()); }
    println!();
    print!("i32 is_positive:");
    for a in ends { print!(" {}", a.is_positive()); }
    println!();
    print!("i32 is_negative:");
    for a in ends { print!(" {}", a.is_negative()); }
    println!();
    print!("i32 wrapping_abs:");
    for a in ends { print!(" {}", a.wrapping_abs()); }
    println!();
    print!("i32 saturating_abs:");
    for a in ends { print!(" {}", a.saturating_abs()); }
    println!();
    print!("i32 saturating_neg:");
    for a in ends { print!(" {}", a.saturating_neg()); }
    println!();
    print!("i32 unsigned_abs:");
    for a in ends { print!(" {}", a.unsigned_abs()); }
    println!();
    print!("i32 checked_abs:");
    for a in ends { print!(" {:?}", a.checked_abs()); }
    println!();
    print!("i32 isqrt:");
    for a in ends { if a >= 0 { print!(" {}", a.isqrt()); } else { print!(" -"); } }
    println!();
    print!("i32 ilog2:");
    for a in ends { if a > 0 { print!(" {}", a.ilog2()); } else { print!(" -"); } }
    println!();
    print!("i32 ilog10:");
    for a in ends { if a > 0 { print!(" {}", a.ilog10()); } else { print!(" -"); } }
    println!();
}

fn of_i64() {
    let ends: [i64; 7] = [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX];
    print!("i64 is:");
    for a in ends { print!(" {}", a); }
    println!();
    print!("i64 count_ones:");
    for a in ends { print!(" {}", a.count_ones()); }
    println!();
    print!("i64 count_zeros:");
    for a in ends { print!(" {}", a.count_zeros()); }
    println!();
    print!("i64 leading_zeros:");
    for a in ends { print!(" {}", a.leading_zeros()); }
    println!();
    print!("i64 trailing_zeros:");
    for a in ends { print!(" {}", a.trailing_zeros()); }
    println!();
    print!("i64 leading_ones:");
    for a in ends { print!(" {}", a.leading_ones()); }
    println!();
    print!("i64 trailing_ones:");
    for a in ends { print!(" {}", a.trailing_ones()); }
    println!();
    print!("i64 swap_bytes:");
    for a in ends { print!(" {}", a.swap_bytes()); }
    println!();
    print!("i64 reverse_bits:");
    for a in ends { print!(" {}", a.reverse_bits()); }
    println!();
    print!("i64 wrapping_neg:");
    for a in ends { print!(" {}", a.wrapping_neg()); }
    println!();
    print!("i64 checked_neg:");
    for a in ends { print!(" {:?}", a.checked_neg()); }
    println!();
    print!("i64 overflowing_neg:");
    for a in ends { print!(" {:?}", a.overflowing_neg()); }
    println!();
    print!("i64 abs:");
    for a in ends { if a != i64::MIN { print!(" {}", a.abs()); } else { print!(" -"); } }
    println!();
    print!("i64 signum:");
    for a in ends { print!(" {}", a.signum()); }
    println!();
    print!("i64 is_positive:");
    for a in ends { print!(" {}", a.is_positive()); }
    println!();
    print!("i64 is_negative:");
    for a in ends { print!(" {}", a.is_negative()); }
    println!();
    print!("i64 wrapping_abs:");
    for a in ends { print!(" {}", a.wrapping_abs()); }
    println!();
    print!("i64 saturating_abs:");
    for a in ends { print!(" {}", a.saturating_abs()); }
    println!();
    print!("i64 saturating_neg:");
    for a in ends { print!(" {}", a.saturating_neg()); }
    println!();
    print!("i64 checked_abs:");
    for a in ends { print!(" {:?}", a.checked_abs()); }
    println!();
    print!("i64 isqrt:");
    for a in ends { if a >= 0 { print!(" {}", a.isqrt()); } else { print!(" -"); } }
    println!();
    print!("i64 ilog2:");
    for a in ends { if a > 0 { print!(" {}", a.ilog2()); } else { print!(" -"); } }
    println!();
    print!("i64 ilog10:");
    for a in ends { if a > 0 { print!(" {}", a.ilog10()); } else { print!(" -"); } }
    println!();
}

fn of_isize() {
    let ends: [isize; 7] = [isize::MIN, isize::MIN + 1, -1, 0, 1, isize::MAX - 1, isize::MAX];
    print!("isize is:");
    for a in ends { print!(" {}", a); }
    println!();
    print!("isize count_ones:");
    for a in ends { print!(" {}", a.count_ones()); }
    println!();
    print!("isize count_zeros:");
    for a in ends { print!(" {}", a.count_zeros()); }
    println!();
    print!("isize leading_zeros:");
    for a in ends { print!(" {}", a.leading_zeros()); }
    println!();
    print!("isize trailing_zeros:");
    for a in ends { print!(" {}", a.trailing_zeros()); }
    println!();
    print!("isize leading_ones:");
    for a in ends { print!(" {}", a.leading_ones()); }
    println!();
    print!("isize trailing_ones:");
    for a in ends { print!(" {}", a.trailing_ones()); }
    println!();
    print!("isize swap_bytes:");
    for a in ends { print!(" {}", a.swap_bytes()); }
    println!();
    print!("isize reverse_bits:");
    for a in ends { print!(" {}", a.reverse_bits()); }
    println!();
    print!("isize wrapping_neg:");
    for a in ends { print!(" {}", a.wrapping_neg()); }
    println!();
    print!("isize checked_neg:");
    for a in ends { print!(" {:?}", a.checked_neg()); }
    println!();
    print!("isize overflowing_neg:");
    for a in ends { print!(" {:?}", a.overflowing_neg()); }
    println!();
    print!("isize abs:");
    for a in ends { if a != isize::MIN { print!(" {}", a.abs()); } else { print!(" -"); } }
    println!();
    print!("isize signum:");
    for a in ends { print!(" {}", a.signum()); }
    println!();
    print!("isize is_positive:");
    for a in ends { print!(" {}", a.is_positive()); }
    println!();
    print!("isize is_negative:");
    for a in ends { print!(" {}", a.is_negative()); }
    println!();
    print!("isize wrapping_abs:");
    for a in ends { print!(" {}", a.wrapping_abs()); }
    println!();
    print!("isize saturating_abs:");
    for a in ends { print!(" {}", a.saturating_abs()); }
    println!();
    print!("isize saturating_neg:");
    for a in ends { print!(" {}", a.saturating_neg()); }
    println!();
    print!("isize checked_abs:");
    for a in ends { print!(" {:?}", a.checked_abs()); }
    println!();
    print!("isize isqrt:");
    for a in ends { if a >= 0 { print!(" {}", a.isqrt()); } else { print!(" -"); } }
    println!();
    print!("isize ilog2:");
    for a in ends { if a > 0 { print!(" {}", a.ilog2()); } else { print!(" -"); } }
    println!();
    print!("isize ilog10:");
    for a in ends { if a > 0 { print!(" {}", a.ilog10()); } else { print!(" -"); } }
    println!();
}

fn of_u8() {
    let ends: [u8; 7] = [0, 1, 2, u8::MAX / 2, u8::MAX / 2 + 1, u8::MAX - 1, u8::MAX];
    print!("u8 is:");
    for a in ends { print!(" {}", a); }
    println!();
    print!("u8 count_ones:");
    for a in ends { print!(" {}", a.count_ones()); }
    println!();
    print!("u8 count_zeros:");
    for a in ends { print!(" {}", a.count_zeros()); }
    println!();
    print!("u8 leading_zeros:");
    for a in ends { print!(" {}", a.leading_zeros()); }
    println!();
    print!("u8 trailing_zeros:");
    for a in ends { print!(" {}", a.trailing_zeros()); }
    println!();
    print!("u8 leading_ones:");
    for a in ends { print!(" {}", a.leading_ones()); }
    println!();
    print!("u8 trailing_ones:");
    for a in ends { print!(" {}", a.trailing_ones()); }
    println!();
    print!("u8 swap_bytes:");
    for a in ends { print!(" {}", a.swap_bytes()); }
    println!();
    print!("u8 reverse_bits:");
    for a in ends { print!(" {}", a.reverse_bits()); }
    println!();
    print!("u8 wrapping_neg:");
    for a in ends { print!(" {}", a.wrapping_neg()); }
    println!();
    print!("u8 checked_neg:");
    for a in ends { print!(" {:?}", a.checked_neg()); }
    println!();
    print!("u8 overflowing_neg:");
    for a in ends { print!(" {:?}", a.overflowing_neg()); }
    println!();
    print!("u8 is_power_of_two:");
    for a in ends { print!(" {}", a.is_power_of_two()); }
    println!();
    print!("u8 next_power_of_two:");
    for a in ends { if a <= u8::MAX / 2 + 1 { print!(" {}", a.next_power_of_two()); } else { print!(" -"); } }
    println!();
    print!("u8 isqrt:");
    for a in ends { print!(" {}", a.isqrt()); }
    println!();
    print!("u8 ilog2:");
    for a in ends { if a > 0 { print!(" {}", a.ilog2()); } else { print!(" -"); } }
    println!();
    print!("u8 ilog10:");
    for a in ends { if a > 0 { print!(" {}", a.ilog10()); } else { print!(" -"); } }
    println!();
}

fn of_u16() {
    let ends: [u16; 7] = [0, 1, 2, u16::MAX / 2, u16::MAX / 2 + 1, u16::MAX - 1, u16::MAX];
    print!("u16 is:");
    for a in ends { print!(" {}", a); }
    println!();
    print!("u16 count_ones:");
    for a in ends { print!(" {}", a.count_ones()); }
    println!();
    print!("u16 count_zeros:");
    for a in ends { print!(" {}", a.count_zeros()); }
    println!();
    print!("u16 leading_zeros:");
    for a in ends { print!(" {}", a.leading_zeros()); }
    println!();
    print!("u16 trailing_zeros:");
    for a in ends { print!(" {}", a.trailing_zeros()); }
    println!();
    print!("u16 leading_ones:");
    for a in ends { print!(" {}", a.leading_ones()); }
    println!();
    print!("u16 trailing_ones:");
    for a in ends { print!(" {}", a.trailing_ones()); }
    println!();
    print!("u16 swap_bytes:");
    for a in ends { print!(" {}", a.swap_bytes()); }
    println!();
    print!("u16 reverse_bits:");
    for a in ends { print!(" {}", a.reverse_bits()); }
    println!();
    print!("u16 wrapping_neg:");
    for a in ends { print!(" {}", a.wrapping_neg()); }
    println!();
    print!("u16 checked_neg:");
    for a in ends { print!(" {:?}", a.checked_neg()); }
    println!();
    print!("u16 overflowing_neg:");
    for a in ends { print!(" {:?}", a.overflowing_neg()); }
    println!();
    print!("u16 is_power_of_two:");
    for a in ends { print!(" {}", a.is_power_of_two()); }
    println!();
    print!("u16 next_power_of_two:");
    for a in ends { if a <= u16::MAX / 2 + 1 { print!(" {}", a.next_power_of_two()); } else { print!(" -"); } }
    println!();
    print!("u16 isqrt:");
    for a in ends { print!(" {}", a.isqrt()); }
    println!();
    print!("u16 ilog2:");
    for a in ends { if a > 0 { print!(" {}", a.ilog2()); } else { print!(" -"); } }
    println!();
    print!("u16 ilog10:");
    for a in ends { if a > 0 { print!(" {}", a.ilog10()); } else { print!(" -"); } }
    println!();
}

fn of_u32() {
    let ends: [u32; 7] = [0, 1, 2, u32::MAX / 2, u32::MAX / 2 + 1, u32::MAX - 1, u32::MAX];
    print!("u32 is:");
    for a in ends { print!(" {}", a); }
    println!();
    print!("u32 count_ones:");
    for a in ends { print!(" {}", a.count_ones()); }
    println!();
    print!("u32 count_zeros:");
    for a in ends { print!(" {}", a.count_zeros()); }
    println!();
    print!("u32 leading_zeros:");
    for a in ends { print!(" {}", a.leading_zeros()); }
    println!();
    print!("u32 trailing_zeros:");
    for a in ends { print!(" {}", a.trailing_zeros()); }
    println!();
    print!("u32 leading_ones:");
    for a in ends { print!(" {}", a.leading_ones()); }
    println!();
    print!("u32 trailing_ones:");
    for a in ends { print!(" {}", a.trailing_ones()); }
    println!();
    print!("u32 swap_bytes:");
    for a in ends { print!(" {}", a.swap_bytes()); }
    println!();
    print!("u32 reverse_bits:");
    for a in ends { print!(" {}", a.reverse_bits()); }
    println!();
    print!("u32 wrapping_neg:");
    for a in ends { print!(" {}", a.wrapping_neg()); }
    println!();
    print!("u32 checked_neg:");
    for a in ends { print!(" {:?}", a.checked_neg()); }
    println!();
    print!("u32 overflowing_neg:");
    for a in ends { print!(" {:?}", a.overflowing_neg()); }
    println!();
    print!("u32 is_power_of_two:");
    for a in ends { print!(" {}", a.is_power_of_two()); }
    println!();
    print!("u32 next_power_of_two:");
    for a in ends { if a <= u32::MAX / 2 + 1 { print!(" {}", a.next_power_of_two()); } else { print!(" -"); } }
    println!();
    print!("u32 isqrt:");
    for a in ends { print!(" {}", a.isqrt()); }
    println!();
    print!("u32 ilog2:");
    for a in ends { if a > 0 { print!(" {}", a.ilog2()); } else { print!(" -"); } }
    println!();
    print!("u32 ilog10:");
    for a in ends { if a > 0 { print!(" {}", a.ilog10()); } else { print!(" -"); } }
    println!();
}

fn of_u64() {
    let ends: [u64; 7] = [0, 1, 2, u64::MAX / 2, u64::MAX / 2 + 1, u64::MAX - 1, u64::MAX];
    print!("u64 is:");
    for a in ends { print!(" {}", a); }
    println!();
    print!("u64 count_ones:");
    for a in ends { print!(" {}", a.count_ones()); }
    println!();
    print!("u64 count_zeros:");
    for a in ends { print!(" {}", a.count_zeros()); }
    println!();
    print!("u64 leading_zeros:");
    for a in ends { print!(" {}", a.leading_zeros()); }
    println!();
    print!("u64 trailing_zeros:");
    for a in ends { print!(" {}", a.trailing_zeros()); }
    println!();
    print!("u64 leading_ones:");
    for a in ends { print!(" {}", a.leading_ones()); }
    println!();
    print!("u64 trailing_ones:");
    for a in ends { print!(" {}", a.trailing_ones()); }
    println!();
    print!("u64 swap_bytes:");
    for a in ends { print!(" {}", a.swap_bytes()); }
    println!();
    print!("u64 reverse_bits:");
    for a in ends { print!(" {}", a.reverse_bits()); }
    println!();
    print!("u64 wrapping_neg:");
    for a in ends { print!(" {}", a.wrapping_neg()); }
    println!();
    print!("u64 checked_neg:");
    for a in ends { print!(" {:?}", a.checked_neg()); }
    println!();
    print!("u64 overflowing_neg:");
    for a in ends { print!(" {:?}", a.overflowing_neg()); }
    println!();
    print!("u64 is_power_of_two:");
    for a in ends { print!(" {}", a.is_power_of_two()); }
    println!();
    print!("u64 next_power_of_two:");
    for a in ends { if a <= u64::MAX / 2 + 1 { print!(" {}", a.next_power_of_two()); } else { print!(" -"); } }
    println!();
    print!("u64 isqrt:");
    for a in ends { print!(" {}", a.isqrt()); }
    println!();
    print!("u64 ilog2:");
    for a in ends { if a > 0 { print!(" {}", a.ilog2()); } else { print!(" -"); } }
    println!();
    print!("u64 ilog10:");
    for a in ends { if a > 0 { print!(" {}", a.ilog10()); } else { print!(" -"); } }
    println!();
}

fn of_usize() {
    let ends: [usize; 7] = [0, 1, 2, (u64::MAX as usize) / 2, (u64::MAX as usize) / 2 + 1, (u64::MAX as usize) - 1, (u64::MAX as usize)];
    print!("usize is:");
    for a in ends { print!(" {}", a); }
    println!();
    print!("usize count_ones:");
    for a in ends { print!(" {}", a.count_ones()); }
    println!();
    print!("usize count_zeros:");
    for a in ends { print!(" {}", a.count_zeros()); }
    println!();
    print!("usize leading_zeros:");
    for a in ends { print!(" {}", a.leading_zeros()); }
    println!();
    print!("usize trailing_zeros:");
    for a in ends { print!(" {}", a.trailing_zeros()); }
    println!();
    print!("usize leading_ones:");
    for a in ends { print!(" {}", a.leading_ones()); }
    println!();
    print!("usize trailing_ones:");
    for a in ends { print!(" {}", a.trailing_ones()); }
    println!();
    print!("usize swap_bytes:");
    for a in ends { print!(" {}", a.swap_bytes()); }
    println!();
    print!("usize reverse_bits:");
    for a in ends { print!(" {}", a.reverse_bits()); }
    println!();
    print!("usize wrapping_neg:");
    for a in ends { print!(" {}", a.wrapping_neg()); }
    println!();
    print!("usize checked_neg:");
    for a in ends { print!(" {:?}", a.checked_neg()); }
    println!();
    print!("usize overflowing_neg:");
    for a in ends { print!(" {:?}", a.overflowing_neg()); }
    println!();
    print!("usize is_power_of_two:");
    for a in ends { print!(" {}", a.is_power_of_two()); }
    println!();
    print!("usize next_power_of_two:");
    for a in ends { if a <= (u64::MAX as usize) / 2 + 1 { print!(" {}", a.next_power_of_two()); } else { print!(" -"); } }
    println!();
    print!("usize isqrt:");
    for a in ends { print!(" {}", a.isqrt()); }
    println!();
    print!("usize ilog2:");
    for a in ends { if a > 0 { print!(" {}", a.ilog2()); } else { print!(" -"); } }
    println!();
    print!("usize ilog10:");
    for a in ends { if a > 0 { print!(" {}", a.ilog10()); } else { print!(" -"); } }
    println!();
}
