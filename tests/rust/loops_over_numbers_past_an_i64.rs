// Loops over numbers without a sign that are larger than an `i64`, or that end there.
fn find(target: u64) -> Option<u64> {
    for nonce in 0..u64::MAX {
        if nonce.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56 == target {
            return Some(nonce);
        }
    }
    None
}

fn count(from: u64, to: u64) -> usize {
    let mut n = 0;
    for i in from..to {
        n += 1;
        if i % 7 == 3 {
            break;
        }
    }
    n
}

fn main() {
    println!("{:?} {:?}", find(0), find(77));
    println!("{} {}", count(0, u64::MAX), count(1 << 63, u64::MAX));
    println!("{} {}", count(5, 5), count(u64::MAX, 3));
    let top = 1u64 << 63;
    for i in top - 2..top + 2 {
        print!("{i} ");
    }
    println!();
    for i in u64::MAX - 2..=u64::MAX {
        print!("{i} ");
    }
    println!();
    for i in 0u64..3 {
        print!("{} ", !i);
    }
    println!();
    for i in (0u64..=2).rev() {
        print!("{i} ");
    }
    println!();
    for i in 5..usize::MAX {
        if i > 6 {
            break;
        }
        print!("{i} ");
    }
    println!();
}
