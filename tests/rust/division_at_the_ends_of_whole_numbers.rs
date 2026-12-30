// Division where it has no answer in the type: by zero, and the least number by -1.
// A `-` stands where Rust ends the program.
fn main() {
    of_i8();
    of_u8();
    of_u32();
    of_i64();
    of_u64();
}

fn of_i8() {
    let ends: [i8; 7] = [i8::MIN, i8::MIN + 1, -1, 0, 1, i8::MAX - 1, i8::MAX];
    let by: [i8; 5] = [i8::MIN, -1, 0, 2, i8::MAX];
    for a in ends {
        print!("i8 checked_div {}:", a);
        for b in by { print!(" {:?}", a.checked_div(b)); }
        println!();
        print!("i8 checked_rem {}:", a);
        for b in by { print!(" {:?}", a.checked_rem(b)); }
        println!();
        print!("i8 wrapping_div {}:", a);
        for b in by { if b != 0 { print!(" {}", a.wrapping_div(b)); } else { print!(" -"); } }
        println!();
        print!("i8 wrapping_rem {}:", a);
        for b in by { if b != 0 { print!(" {}", a.wrapping_rem(b)); } else { print!(" -"); } }
        println!();
        print!("i8 div_euclid {}:", a);
        for b in by { if b != 0 && !(a == i8::MIN && b == -1) { print!(" {}", a.div_euclid(b)); } else { print!(" -"); } }
        println!();
        print!("i8 rem_euclid {}:", a);
        for b in by { if b != 0 && !(a == i8::MIN && b == -1) { print!(" {}", a.rem_euclid(b)); } else { print!(" -"); } }
        println!();
    }
}

fn of_u8() {
    let ends: [u8; 7] = [0, 1, 2, u8::MAX / 2, u8::MAX / 2 + 1, u8::MAX - 1, u8::MAX];
    let by: [u8; 5] = [0, 1, 2, u8::MAX / 2 + 1, u8::MAX];
    for a in ends {
        print!("u8 checked_div {}:", a);
        for b in by { print!(" {:?}", a.checked_div(b)); }
        println!();
        print!("u8 checked_rem {}:", a);
        for b in by { print!(" {:?}", a.checked_rem(b)); }
        println!();
        print!("u8 wrapping_div {}:", a);
        for b in by { if b != 0 { print!(" {}", a.wrapping_div(b)); } else { print!(" -"); } }
        println!();
        print!("u8 wrapping_rem {}:", a);
        for b in by { if b != 0 { print!(" {}", a.wrapping_rem(b)); } else { print!(" -"); } }
        println!();
        print!("u8 div_euclid {}:", a);
        for b in by { if b != 0 { print!(" {}", a.div_euclid(b)); } else { print!(" -"); } }
        println!();
        print!("u8 rem_euclid {}:", a);
        for b in by { if b != 0 { print!(" {}", a.rem_euclid(b)); } else { print!(" -"); } }
        println!();
        print!("u8 div_ceil {}:", a);
        for b in by { if b != 0 { print!(" {}", a.div_ceil(b)); } else { print!(" -"); } }
        println!();
    }
}

fn of_u32() {
    let ends: [u32; 7] = [0, 1, 2, u32::MAX / 2, u32::MAX / 2 + 1, u32::MAX - 1, u32::MAX];
    let by: [u32; 5] = [0, 1, 2, u32::MAX / 2 + 1, u32::MAX];
    for a in ends {
        print!("u32 checked_div {}:", a);
        for b in by { print!(" {:?}", a.checked_div(b)); }
        println!();
        print!("u32 checked_rem {}:", a);
        for b in by { print!(" {:?}", a.checked_rem(b)); }
        println!();
        print!("u32 wrapping_div {}:", a);
        for b in by { if b != 0 { print!(" {}", a.wrapping_div(b)); } else { print!(" -"); } }
        println!();
        print!("u32 wrapping_rem {}:", a);
        for b in by { if b != 0 { print!(" {}", a.wrapping_rem(b)); } else { print!(" -"); } }
        println!();
        print!("u32 div_euclid {}:", a);
        for b in by { if b != 0 { print!(" {}", a.div_euclid(b)); } else { print!(" -"); } }
        println!();
        print!("u32 rem_euclid {}:", a);
        for b in by { if b != 0 { print!(" {}", a.rem_euclid(b)); } else { print!(" -"); } }
        println!();
        print!("u32 div_ceil {}:", a);
        for b in by { if b != 0 { print!(" {}", a.div_ceil(b)); } else { print!(" -"); } }
        println!();
    }
}

fn of_i64() {
    let ends: [i64; 7] = [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX];
    let by: [i64; 5] = [i64::MIN, -1, 0, 2, i64::MAX];
    for a in ends {
        print!("i64 checked_div {}:", a);
        for b in by { print!(" {:?}", a.checked_div(b)); }
        println!();
        print!("i64 checked_rem {}:", a);
        for b in by { print!(" {:?}", a.checked_rem(b)); }
        println!();
        print!("i64 wrapping_div {}:", a);
        for b in by { if b != 0 { print!(" {}", a.wrapping_div(b)); } else { print!(" -"); } }
        println!();
        print!("i64 wrapping_rem {}:", a);
        for b in by { if b != 0 { print!(" {}", a.wrapping_rem(b)); } else { print!(" -"); } }
        println!();
        print!("i64 div_euclid {}:", a);
        for b in by { if b != 0 && !(a == i64::MIN && b == -1) { print!(" {}", a.div_euclid(b)); } else { print!(" -"); } }
        println!();
        print!("i64 rem_euclid {}:", a);
        for b in by { if b != 0 && !(a == i64::MIN && b == -1) { print!(" {}", a.rem_euclid(b)); } else { print!(" -"); } }
        println!();
    }
}

fn of_u64() {
    let ends: [u64; 7] = [0, 1, 2, u64::MAX / 2, u64::MAX / 2 + 1, u64::MAX - 1, u64::MAX];
    let by: [u64; 5] = [0, 1, 2, u64::MAX / 2 + 1, u64::MAX];
    for a in ends {
        print!("u64 checked_div {}:", a);
        for b in by { print!(" {:?}", a.checked_div(b)); }
        println!();
        print!("u64 checked_rem {}:", a);
        for b in by { print!(" {:?}", a.checked_rem(b)); }
        println!();
        print!("u64 wrapping_div {}:", a);
        for b in by { if b != 0 { print!(" {}", a.wrapping_div(b)); } else { print!(" -"); } }
        println!();
        print!("u64 wrapping_rem {}:", a);
        for b in by { if b != 0 { print!(" {}", a.wrapping_rem(b)); } else { print!(" -"); } }
        println!();
        print!("u64 div_euclid {}:", a);
        for b in by { if b != 0 { print!(" {}", a.div_euclid(b)); } else { print!(" -"); } }
        println!();
        print!("u64 rem_euclid {}:", a);
        for b in by { if b != 0 { print!(" {}", a.rem_euclid(b)); } else { print!(" -"); } }
        println!();
        print!("u64 div_ceil {}:", a);
        for b in by { if b != 0 { print!(" {}", a.div_ceil(b)); } else { print!(" -"); } }
        println!();
    }
}
