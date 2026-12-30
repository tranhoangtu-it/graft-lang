// What functions of a number give is a number of a kind as well: how many bits there are and a
// digit are a `u32`, the size of a negative number is one without a sign.
fn main() {
    let x = 0x00ff_0000u32;
    println!("{:?} {}", x.leading_zeros().checked_sub(40), !x.leading_zeros());
    println!("{:?} {}", x.trailing_zeros().checked_sub(17), x.count_ones().wrapping_sub(9));
    println!("{} {}", x.count_zeros().saturating_sub(90), 1000u32.ilog2().wrapping_sub(12));
    println!("{:?} {}", 1000u64.ilog10().checked_sub(4), 5u64.leading_zeros().abs_diff(70));
    println!("{:?}", '7'.to_digit(10).unwrap().checked_sub(8));
    println!("{:?}", '7'.to_digit(10).map(|d| d.wrapping_sub(8)));
    let mut sum = 0;
    for (i, c) in "4539148803436467".chars().rev().enumerate() {
        let mut d = c.to_digit(10).unwrap();
        if i % 2 == 1 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
    }
    println!("{} {} {}", sum % 10 == 0, sum, !sum);
    let mut bits = 0;
    for w in [1u64, 255, u64::MAX] {
        bits += w.count_ones();
    }
    println!("{bits} {:?} {}", bits.checked_sub(100), bits.leading_zeros());
    println!("{} {}", i64::MIN.unsigned_abs(), i32::MIN.unsigned_abs());
    let (a, b, c) = (-128i8, -7i64, -300i16);
    println!("{} {}", a.unsigned_abs(), !a.unsigned_abs());
    println!("{} {:?}", !b.unsigned_abs(), b.unsigned_abs().checked_sub(8));
    println!("{} {}", c.unsigned_abs(), c.unsigned_abs().wrapping_sub(301));
    println!("{} {} {}", !(-5i32).abs_diff(3), !3u8.abs_diff(9), !c.abs_diff(1));
    println!("{} {}", !200u16.isqrt(), (-7i32).rem_euclid(3).wrapping_sub(i32::MAX));
    // An exponent is a `u32`, and so is by how many bits something is moved.
    let (e, by) = (3, 4);
    println!("{} {}", 2u16.pow(e), !e);
    println!("{} {} {:?}", 1u8.rotate_left(by), !by, by.checked_sub(5));
    // A length has no sign either.
    let v = vec![1, 2, 3];
    println!("{} {:x} {}", !v.len(), !v.len(), 10 & !(v.len() - 1));
    let at = 1;
    println!("{} {}", v[at], !at);
}
