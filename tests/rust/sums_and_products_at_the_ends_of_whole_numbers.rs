// Sums, differences and products where they leave the type: each kind of whole number
// says in its own way that the result has no room, by nothing, by a mark, by going round
// or by stopping at the end.
fn main() {
    of_i8();
    of_u8();
    of_u32();
    of_i64();
    of_u64();
}

fn of_i8() {
    let ends: [i8; 7] = [i8::MIN, i8::MIN + 1, -1, 0, 1, i8::MAX - 1, i8::MAX];
    let seconds: [i8; 4] = [i8::MIN, -1, 2, i8::MAX];
    for a in ends {
        print!("i8 checked_add {}:", a);
        for b in seconds { print!(" {:?}", a.checked_add(b)); }
        println!();
        print!("i8 checked_sub {}:", a);
        for b in seconds { print!(" {:?}", a.checked_sub(b)); }
        println!();
        print!("i8 checked_mul {}:", a);
        for b in seconds { print!(" {:?}", a.checked_mul(b)); }
        println!();
        print!("i8 overflowing_add {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_add(b)); }
        println!();
        print!("i8 overflowing_sub {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_sub(b)); }
        println!();
        print!("i8 overflowing_mul {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_mul(b)); }
        println!();
        print!("i8 wrapping_add {}:", a);
        for b in seconds { print!(" {}", a.wrapping_add(b)); }
        println!();
        print!("i8 wrapping_sub {}:", a);
        for b in seconds { print!(" {}", a.wrapping_sub(b)); }
        println!();
        print!("i8 wrapping_mul {}:", a);
        for b in seconds { print!(" {}", a.wrapping_mul(b)); }
        println!();
        print!("i8 saturating_add {}:", a);
        for b in seconds { print!(" {}", a.saturating_add(b)); }
        println!();
        print!("i8 saturating_sub {}:", a);
        for b in seconds { print!(" {}", a.saturating_sub(b)); }
        println!();
        print!("i8 saturating_mul {}:", a);
        for b in seconds { print!(" {}", a.saturating_mul(b)); }
        println!();
        print!("i8 abs_diff {}:", a);
        for b in seconds { print!(" {}", a.abs_diff(b)); }
        println!();
    }
}

fn of_u8() {
    let ends: [u8; 7] = [0, 1, 2, u8::MAX / 2, u8::MAX / 2 + 1, u8::MAX - 1, u8::MAX];
    let seconds: [u8; 4] = [1, 2, u8::MAX / 2 + 1, u8::MAX];
    for a in ends {
        print!("u8 checked_add {}:", a);
        for b in seconds { print!(" {:?}", a.checked_add(b)); }
        println!();
        print!("u8 checked_sub {}:", a);
        for b in seconds { print!(" {:?}", a.checked_sub(b)); }
        println!();
        print!("u8 checked_mul {}:", a);
        for b in seconds { print!(" {:?}", a.checked_mul(b)); }
        println!();
        print!("u8 overflowing_add {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_add(b)); }
        println!();
        print!("u8 overflowing_sub {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_sub(b)); }
        println!();
        print!("u8 overflowing_mul {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_mul(b)); }
        println!();
        print!("u8 wrapping_add {}:", a);
        for b in seconds { print!(" {}", a.wrapping_add(b)); }
        println!();
        print!("u8 wrapping_sub {}:", a);
        for b in seconds { print!(" {}", a.wrapping_sub(b)); }
        println!();
        print!("u8 wrapping_mul {}:", a);
        for b in seconds { print!(" {}", a.wrapping_mul(b)); }
        println!();
        print!("u8 saturating_add {}:", a);
        for b in seconds { print!(" {}", a.saturating_add(b)); }
        println!();
        print!("u8 saturating_sub {}:", a);
        for b in seconds { print!(" {}", a.saturating_sub(b)); }
        println!();
        print!("u8 saturating_mul {}:", a);
        for b in seconds { print!(" {}", a.saturating_mul(b)); }
        println!();
        print!("u8 abs_diff {}:", a);
        for b in seconds { print!(" {}", a.abs_diff(b)); }
        println!();
    }
}

fn of_u32() {
    let ends: [u32; 7] = [0, 1, 2, u32::MAX / 2, u32::MAX / 2 + 1, u32::MAX - 1, u32::MAX];
    let seconds: [u32; 4] = [1, 2, u32::MAX / 2 + 1, u32::MAX];
    for a in ends {
        print!("u32 checked_add {}:", a);
        for b in seconds { print!(" {:?}", a.checked_add(b)); }
        println!();
        print!("u32 checked_sub {}:", a);
        for b in seconds { print!(" {:?}", a.checked_sub(b)); }
        println!();
        print!("u32 checked_mul {}:", a);
        for b in seconds { print!(" {:?}", a.checked_mul(b)); }
        println!();
        print!("u32 overflowing_add {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_add(b)); }
        println!();
        print!("u32 overflowing_sub {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_sub(b)); }
        println!();
        print!("u32 overflowing_mul {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_mul(b)); }
        println!();
        print!("u32 wrapping_add {}:", a);
        for b in seconds { print!(" {}", a.wrapping_add(b)); }
        println!();
        print!("u32 wrapping_sub {}:", a);
        for b in seconds { print!(" {}", a.wrapping_sub(b)); }
        println!();
        print!("u32 wrapping_mul {}:", a);
        for b in seconds { print!(" {}", a.wrapping_mul(b)); }
        println!();
        print!("u32 saturating_add {}:", a);
        for b in seconds { print!(" {}", a.saturating_add(b)); }
        println!();
        print!("u32 saturating_sub {}:", a);
        for b in seconds { print!(" {}", a.saturating_sub(b)); }
        println!();
        print!("u32 saturating_mul {}:", a);
        for b in seconds { print!(" {}", a.saturating_mul(b)); }
        println!();
        print!("u32 abs_diff {}:", a);
        for b in seconds { print!(" {}", a.abs_diff(b)); }
        println!();
    }
}

fn of_i64() {
    let ends: [i64; 7] = [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX];
    let seconds: [i64; 4] = [i64::MIN, -1, 2, i64::MAX];
    for a in ends {
        print!("i64 checked_add {}:", a);
        for b in seconds { print!(" {:?}", a.checked_add(b)); }
        println!();
        print!("i64 checked_sub {}:", a);
        for b in seconds { print!(" {:?}", a.checked_sub(b)); }
        println!();
        print!("i64 checked_mul {}:", a);
        for b in seconds { print!(" {:?}", a.checked_mul(b)); }
        println!();
        print!("i64 overflowing_add {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_add(b)); }
        println!();
        print!("i64 overflowing_sub {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_sub(b)); }
        println!();
        print!("i64 overflowing_mul {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_mul(b)); }
        println!();
        print!("i64 wrapping_add {}:", a);
        for b in seconds { print!(" {}", a.wrapping_add(b)); }
        println!();
        print!("i64 wrapping_sub {}:", a);
        for b in seconds { print!(" {}", a.wrapping_sub(b)); }
        println!();
        print!("i64 wrapping_mul {}:", a);
        for b in seconds { print!(" {}", a.wrapping_mul(b)); }
        println!();
        print!("i64 saturating_add {}:", a);
        for b in seconds { print!(" {}", a.saturating_add(b)); }
        println!();
        print!("i64 saturating_mul {}:", a);
        for b in seconds { print!(" {}", a.saturating_mul(b)); }
        println!();
        print!("i64 abs_diff {}:", a);
        for b in seconds { print!(" {}", a.abs_diff(b)); }
        println!();
    }
}

fn of_u64() {
    let ends: [u64; 7] = [0, 1, 2, u64::MAX / 2, u64::MAX / 2 + 1, u64::MAX - 1, u64::MAX];
    let seconds: [u64; 4] = [1, 2, u64::MAX / 2 + 1, u64::MAX];
    for a in ends {
        print!("u64 checked_add {}:", a);
        for b in seconds { print!(" {:?}", a.checked_add(b)); }
        println!();
        print!("u64 checked_sub {}:", a);
        for b in seconds { print!(" {:?}", a.checked_sub(b)); }
        println!();
        print!("u64 checked_mul {}:", a);
        for b in seconds { print!(" {:?}", a.checked_mul(b)); }
        println!();
        print!("u64 overflowing_add {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_add(b)); }
        println!();
        print!("u64 overflowing_sub {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_sub(b)); }
        println!();
        print!("u64 overflowing_mul {}:", a);
        for b in seconds { print!(" {:?}", a.overflowing_mul(b)); }
        println!();
        print!("u64 wrapping_add {}:", a);
        for b in seconds { print!(" {}", a.wrapping_add(b)); }
        println!();
        print!("u64 wrapping_sub {}:", a);
        for b in seconds { print!(" {}", a.wrapping_sub(b)); }
        println!();
        print!("u64 wrapping_mul {}:", a);
        for b in seconds { print!(" {}", a.wrapping_mul(b)); }
        println!();
        print!("u64 saturating_add {}:", a);
        for b in seconds { print!(" {}", a.saturating_add(b)); }
        println!();
        print!("u64 saturating_sub {}:", a);
        for b in seconds { print!(" {}", a.saturating_sub(b)); }
        println!();
        print!("u64 saturating_mul {}:", a);
        for b in seconds { print!(" {}", a.saturating_mul(b)); }
        println!();
        print!("u64 abs_diff {}:", a);
        for b in seconds { print!(" {}", a.abs_diff(b)); }
        println!();
    }
}
