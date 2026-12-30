// Shifts and turns by as many bits as the type has and more, and powers that leave the
// type, up to the greatest exponent there is.
fn main() {
    of_i8();
    of_u8();
    of_u32();
    of_i64();
    of_u64();
}

fn of_i8() {
    let ends: [i8; 7] = [i8::MIN, i8::MIN + 1, -1, 0, 1, i8::MAX - 1, i8::MAX];
    let turns: [u32; 5] = [0, 1, 7, 8, 9];
    let powers: [u32; 6] = [0, 1, 2, 3, 8, u32::MAX];
    for a in ends {
        print!("i8 rotate_left {}:", a);
        for n in turns { print!(" {}", a.rotate_left(n)); }
        println!();
        print!("i8 rotate_right {}:", a);
        for n in turns { print!(" {}", a.rotate_right(n)); }
        println!();
        print!("i8 wrapping_shl {}:", a);
        for n in turns { print!(" {}", a.wrapping_shl(n)); }
        println!();
        print!("i8 wrapping_shr {}:", a);
        for n in turns { print!(" {}", a.wrapping_shr(n)); }
        println!();
        print!("i8 checked_shl {}:", a);
        for n in turns { print!(" {:?}", a.checked_shl(n)); }
        println!();
        print!("i8 checked_shr {}:", a);
        for n in turns { print!(" {:?}", a.checked_shr(n)); }
        println!();
    }
    for a in ends {
        print!("i8 wrapping_pow {}:", a);
        for n in powers { print!(" {}", a.wrapping_pow(n)); }
        println!();
        print!("i8 saturating_pow {}:", a);
        for n in powers { print!(" {}", a.saturating_pow(n)); }
        println!();
        print!("i8 checked_pow {}:", a);
        for n in powers { print!(" {:?}", a.checked_pow(n)); }
        println!();
        print!("i8 overflowing_pow {}:", a);
        for n in powers { print!(" {:?}", a.overflowing_pow(n)); }
        println!();
    }
}

fn of_u8() {
    let ends: [u8; 7] = [0, 1, 2, u8::MAX / 2, u8::MAX / 2 + 1, u8::MAX - 1, u8::MAX];
    let turns: [u32; 5] = [0, 1, 7, 8, 9];
    let powers: [u32; 6] = [0, 1, 2, 3, 8, u32::MAX];
    for a in ends {
        print!("u8 rotate_left {}:", a);
        for n in turns { print!(" {}", a.rotate_left(n)); }
        println!();
        print!("u8 rotate_right {}:", a);
        for n in turns { print!(" {}", a.rotate_right(n)); }
        println!();
        print!("u8 wrapping_shl {}:", a);
        for n in turns { print!(" {}", a.wrapping_shl(n)); }
        println!();
        print!("u8 wrapping_shr {}:", a);
        for n in turns { print!(" {}", a.wrapping_shr(n)); }
        println!();
        print!("u8 checked_shl {}:", a);
        for n in turns { print!(" {:?}", a.checked_shl(n)); }
        println!();
        print!("u8 checked_shr {}:", a);
        for n in turns { print!(" {:?}", a.checked_shr(n)); }
        println!();
    }
    for a in ends {
        print!("u8 wrapping_pow {}:", a);
        for n in powers { print!(" {}", a.wrapping_pow(n)); }
        println!();
        print!("u8 saturating_pow {}:", a);
        for n in powers { print!(" {}", a.saturating_pow(n)); }
        println!();
        print!("u8 checked_pow {}:", a);
        for n in powers { print!(" {:?}", a.checked_pow(n)); }
        println!();
        print!("u8 overflowing_pow {}:", a);
        for n in powers { print!(" {:?}", a.overflowing_pow(n)); }
        println!();
    }
}

fn of_u32() {
    let ends: [u32; 7] = [0, 1, 2, u32::MAX / 2, u32::MAX / 2 + 1, u32::MAX - 1, u32::MAX];
    let turns: [u32; 5] = [0, 1, 31, 32, 33];
    let powers: [u32; 6] = [0, 1, 2, 3, 32, u32::MAX];
    for a in ends {
        print!("u32 rotate_left {}:", a);
        for n in turns { print!(" {}", a.rotate_left(n)); }
        println!();
        print!("u32 rotate_right {}:", a);
        for n in turns { print!(" {}", a.rotate_right(n)); }
        println!();
        print!("u32 wrapping_shl {}:", a);
        for n in turns { print!(" {}", a.wrapping_shl(n)); }
        println!();
        print!("u32 wrapping_shr {}:", a);
        for n in turns { print!(" {}", a.wrapping_shr(n)); }
        println!();
        print!("u32 checked_shl {}:", a);
        for n in turns { print!(" {:?}", a.checked_shl(n)); }
        println!();
        print!("u32 checked_shr {}:", a);
        for n in turns { print!(" {:?}", a.checked_shr(n)); }
        println!();
    }
    for a in ends {
        print!("u32 wrapping_pow {}:", a);
        for n in powers { print!(" {}", a.wrapping_pow(n)); }
        println!();
        print!("u32 saturating_pow {}:", a);
        for n in powers { print!(" {}", a.saturating_pow(n)); }
        println!();
        print!("u32 checked_pow {}:", a);
        for n in powers { print!(" {:?}", a.checked_pow(n)); }
        println!();
        print!("u32 overflowing_pow {}:", a);
        for n in powers { print!(" {:?}", a.overflowing_pow(n)); }
        println!();
    }
}

fn of_i64() {
    let ends: [i64; 7] = [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX];
    let turns: [u32; 5] = [0, 1, 63, 64, 65];
    let powers: [u32; 6] = [0, 1, 2, 3, 64, u32::MAX];
    for a in ends {
        print!("i64 rotate_left {}:", a);
        for n in turns { print!(" {}", a.rotate_left(n)); }
        println!();
        print!("i64 rotate_right {}:", a);
        for n in turns { print!(" {}", a.rotate_right(n)); }
        println!();
        print!("i64 wrapping_shl {}:", a);
        for n in turns { print!(" {}", a.wrapping_shl(n)); }
        println!();
        print!("i64 wrapping_shr {}:", a);
        for n in turns { print!(" {}", a.wrapping_shr(n)); }
        println!();
        print!("i64 checked_shl {}:", a);
        for n in turns { print!(" {:?}", a.checked_shl(n)); }
        println!();
        print!("i64 checked_shr {}:", a);
        for n in turns { print!(" {:?}", a.checked_shr(n)); }
        println!();
    }
    for a in ends {
        print!("i64 wrapping_pow {}:", a);
        for n in powers { print!(" {}", a.wrapping_pow(n)); }
        println!();
        print!("i64 saturating_pow {}:", a);
        for n in powers { print!(" {}", a.saturating_pow(n)); }
        println!();
        print!("i64 checked_pow {}:", a);
        for n in powers { print!(" {:?}", a.checked_pow(n)); }
        println!();
        print!("i64 overflowing_pow {}:", a);
        for n in powers { print!(" {:?}", a.overflowing_pow(n)); }
        println!();
    }
}

fn of_u64() {
    let ends: [u64; 7] = [0, 1, 2, u64::MAX / 2, u64::MAX / 2 + 1, u64::MAX - 1, u64::MAX];
    let turns: [u32; 5] = [0, 1, 63, 64, 65];
    let powers: [u32; 6] = [0, 1, 2, 3, 64, u32::MAX];
    for a in ends {
        print!("u64 rotate_left {}:", a);
        for n in turns { print!(" {}", a.rotate_left(n)); }
        println!();
        print!("u64 rotate_right {}:", a);
        for n in turns { print!(" {}", a.rotate_right(n)); }
        println!();
        print!("u64 wrapping_shl {}:", a);
        for n in turns { print!(" {}", a.wrapping_shl(n)); }
        println!();
        print!("u64 wrapping_shr {}:", a);
        for n in turns { print!(" {}", a.wrapping_shr(n)); }
        println!();
        print!("u64 checked_shl {}:", a);
        for n in turns { print!(" {:?}", a.checked_shl(n)); }
        println!();
        print!("u64 checked_shr {}:", a);
        for n in turns { print!(" {:?}", a.checked_shr(n)); }
        println!();
    }
    for a in ends {
        print!("u64 wrapping_pow {}:", a);
        for n in powers { print!(" {}", a.wrapping_pow(n)); }
        println!();
        print!("u64 saturating_pow {}:", a);
        for n in powers { print!(" {}", a.saturating_pow(n)); }
        println!();
        print!("u64 checked_pow {}:", a);
        for n in powers { print!(" {:?}", a.checked_pow(n)); }
        println!();
        print!("u64 overflowing_pow {}:", a);
        for n in powers { print!(" {:?}", a.overflowing_pow(n)); }
        println!();
    }
}
