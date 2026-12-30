// Whole numbers in the digits of base 2, 8 and 16 and with an exponent. A negative number
// shows the bits it is kept in, as many as its type has.
fn main() {
    of_i8();
    of_u8();
    of_u32();
    of_i64();
    of_u64();
}

fn of_i8() {
    let ends: [i8; 7] = [i8::MIN, i8::MIN + 1, -1, 0, 1, i8::MAX - 1, i8::MAX];
    print!("i8 {}:", "{:b}");
    for a in ends { print!(" {:b}", a); }
    println!();
    print!("i8 {}:", "{:o}");
    for a in ends { print!(" {:o}", a); }
    println!();
    print!("i8 {}:", "{:x}");
    for a in ends { print!(" {:x}", a); }
    println!();
    print!("i8 {}:", "{:X}");
    for a in ends { print!(" {:X}", a); }
    println!();
    print!("i8 {}:", "{:#b}");
    for a in ends { print!(" {:#b}", a); }
    println!();
    print!("i8 {}:", "{:#o}");
    for a in ends { print!(" {:#o}", a); }
    println!();
    print!("i8 {}:", "{:#x}");
    for a in ends { print!(" {:#x}", a); }
    println!();
    print!("i8 {}:", "{:#X}");
    for a in ends { print!(" {:#X}", a); }
    println!();
    print!("i8 {}:", "{:09b}");
    for a in ends { print!(" {:09b}", a); }
    println!();
    print!("i8 {}:", "{:#011b}");
    for a in ends { print!(" {:#011b}", a); }
    println!();
    print!("i8 {}:", "{:<20b}|");
    for a in ends { print!(" {:<20b}|", a); }
    println!();
    print!("i8 {}:", "{:^20b}|");
    for a in ends { print!(" {:^20b}|", a); }
    println!();
    print!("i8 {}:", "{:_>20b}|");
    for a in ends { print!(" {:_>20b}|", a); }
    println!();
    print!("i8 {}:", "{:066b}");
    for a in ends { print!(" {:066b}", a); }
    println!();
    print!("i8 {}:", "{:#70b}");
    for a in ends { print!(" {:#70b}", a); }
    println!();
    print!("i8 {}:", "{:06o}");
    for a in ends { print!(" {:06o}", a); }
    println!();
    print!("i8 {}:", "{:#08o}");
    for a in ends { print!(" {:#08o}", a); }
    println!();
    print!("i8 {}:", "{:^24o}|");
    for a in ends { print!(" {:^24o}|", a); }
    println!();
    print!("i8 {}:", "{:024o}");
    for a in ends { print!(" {:024o}", a); }
    println!();
    print!("i8 {}:", "{:06x}");
    for a in ends { print!(" {:06x}", a); }
    println!();
    print!("i8 {}:", "{:#06x}");
    for a in ends { print!(" {:#06x}", a); }
    println!();
    print!("i8 {}:", "{:^18x}|");
    for a in ends { print!(" {:^18x}|", a); }
    println!();
    print!("i8 {}:", "{:018x}");
    for a in ends { print!(" {:018x}", a); }
    println!();
    print!("i8 {}:", "{:#020X}");
    for a in ends { print!(" {:#020X}", a); }
    println!();
    print!("i8 {}:", "{:e}");
    for a in ends { print!(" {:e}", a); }
    println!();
    print!("i8 {}:", "{:12e}|");
    for a in ends { print!(" {:12e}|", a); }
    println!();
    print!("i8 {}:", "{:<12e}|");
    for a in ends { print!(" {:<12e}|", a); }
    println!();
    print!("i8 {}:", "{:012e}");
    for a in ends { print!(" {:012e}", a); }
    println!();
    print!("i8 {}:", "{:+e}");
    for a in ends { print!(" {:+e}", a); }
    println!();
    print!("i8 {}:", "{:+}");
    for a in ends { print!(" {:+}", a); }
    println!();
    print!("i8 {}:", "{:+06}");
    for a in ends { print!(" {:+06}", a); }
    println!();
    print!("i8 {}:", "{:024}");
    for a in ends { print!(" {:024}", a); }
    println!();
}

fn of_u8() {
    let ends: [u8; 7] = [0, 1, 2, u8::MAX / 2, u8::MAX / 2 + 1, u8::MAX - 1, u8::MAX];
    print!("u8 {}:", "{:b}");
    for a in ends { print!(" {:b}", a); }
    println!();
    print!("u8 {}:", "{:o}");
    for a in ends { print!(" {:o}", a); }
    println!();
    print!("u8 {}:", "{:x}");
    for a in ends { print!(" {:x}", a); }
    println!();
    print!("u8 {}:", "{:X}");
    for a in ends { print!(" {:X}", a); }
    println!();
    print!("u8 {}:", "{:#b}");
    for a in ends { print!(" {:#b}", a); }
    println!();
    print!("u8 {}:", "{:#o}");
    for a in ends { print!(" {:#o}", a); }
    println!();
    print!("u8 {}:", "{:#x}");
    for a in ends { print!(" {:#x}", a); }
    println!();
    print!("u8 {}:", "{:#X}");
    for a in ends { print!(" {:#X}", a); }
    println!();
    print!("u8 {}:", "{:09b}");
    for a in ends { print!(" {:09b}", a); }
    println!();
    print!("u8 {}:", "{:#011b}");
    for a in ends { print!(" {:#011b}", a); }
    println!();
    print!("u8 {}:", "{:<20b}|");
    for a in ends { print!(" {:<20b}|", a); }
    println!();
    print!("u8 {}:", "{:^20b}|");
    for a in ends { print!(" {:^20b}|", a); }
    println!();
    print!("u8 {}:", "{:_>20b}|");
    for a in ends { print!(" {:_>20b}|", a); }
    println!();
    print!("u8 {}:", "{:066b}");
    for a in ends { print!(" {:066b}", a); }
    println!();
    print!("u8 {}:", "{:#70b}");
    for a in ends { print!(" {:#70b}", a); }
    println!();
    print!("u8 {}:", "{:06o}");
    for a in ends { print!(" {:06o}", a); }
    println!();
    print!("u8 {}:", "{:#08o}");
    for a in ends { print!(" {:#08o}", a); }
    println!();
    print!("u8 {}:", "{:^24o}|");
    for a in ends { print!(" {:^24o}|", a); }
    println!();
    print!("u8 {}:", "{:024o}");
    for a in ends { print!(" {:024o}", a); }
    println!();
    print!("u8 {}:", "{:06x}");
    for a in ends { print!(" {:06x}", a); }
    println!();
    print!("u8 {}:", "{:#06x}");
    for a in ends { print!(" {:#06x}", a); }
    println!();
    print!("u8 {}:", "{:^18x}|");
    for a in ends { print!(" {:^18x}|", a); }
    println!();
    print!("u8 {}:", "{:018x}");
    for a in ends { print!(" {:018x}", a); }
    println!();
    print!("u8 {}:", "{:#020X}");
    for a in ends { print!(" {:#020X}", a); }
    println!();
    print!("u8 {}:", "{:e}");
    for a in ends { print!(" {:e}", a); }
    println!();
    print!("u8 {}:", "{:12e}|");
    for a in ends { print!(" {:12e}|", a); }
    println!();
    print!("u8 {}:", "{:<12e}|");
    for a in ends { print!(" {:<12e}|", a); }
    println!();
    print!("u8 {}:", "{:012e}");
    for a in ends { print!(" {:012e}", a); }
    println!();
    print!("u8 {}:", "{:+e}");
    for a in ends { print!(" {:+e}", a); }
    println!();
    print!("u8 {}:", "{:+}");
    for a in ends { print!(" {:+}", a); }
    println!();
    print!("u8 {}:", "{:+06}");
    for a in ends { print!(" {:+06}", a); }
    println!();
    print!("u8 {}:", "{:024}");
    for a in ends { print!(" {:024}", a); }
    println!();
}

fn of_u32() {
    let ends: [u32; 7] = [0, 1, 2, u32::MAX / 2, u32::MAX / 2 + 1, u32::MAX - 1, u32::MAX];
    print!("u32 {}:", "{:b}");
    for a in ends { print!(" {:b}", a); }
    println!();
    print!("u32 {}:", "{:o}");
    for a in ends { print!(" {:o}", a); }
    println!();
    print!("u32 {}:", "{:x}");
    for a in ends { print!(" {:x}", a); }
    println!();
    print!("u32 {}:", "{:X}");
    for a in ends { print!(" {:X}", a); }
    println!();
    print!("u32 {}:", "{:#b}");
    for a in ends { print!(" {:#b}", a); }
    println!();
    print!("u32 {}:", "{:#o}");
    for a in ends { print!(" {:#o}", a); }
    println!();
    print!("u32 {}:", "{:#x}");
    for a in ends { print!(" {:#x}", a); }
    println!();
    print!("u32 {}:", "{:#X}");
    for a in ends { print!(" {:#X}", a); }
    println!();
    print!("u32 {}:", "{:09b}");
    for a in ends { print!(" {:09b}", a); }
    println!();
    print!("u32 {}:", "{:#011b}");
    for a in ends { print!(" {:#011b}", a); }
    println!();
    print!("u32 {}:", "{:<20b}|");
    for a in ends { print!(" {:<20b}|", a); }
    println!();
    print!("u32 {}:", "{:^20b}|");
    for a in ends { print!(" {:^20b}|", a); }
    println!();
    print!("u32 {}:", "{:_>20b}|");
    for a in ends { print!(" {:_>20b}|", a); }
    println!();
    print!("u32 {}:", "{:066b}");
    for a in ends { print!(" {:066b}", a); }
    println!();
    print!("u32 {}:", "{:#70b}");
    for a in ends { print!(" {:#70b}", a); }
    println!();
    print!("u32 {}:", "{:06o}");
    for a in ends { print!(" {:06o}", a); }
    println!();
    print!("u32 {}:", "{:#08o}");
    for a in ends { print!(" {:#08o}", a); }
    println!();
    print!("u32 {}:", "{:^24o}|");
    for a in ends { print!(" {:^24o}|", a); }
    println!();
    print!("u32 {}:", "{:024o}");
    for a in ends { print!(" {:024o}", a); }
    println!();
    print!("u32 {}:", "{:06x}");
    for a in ends { print!(" {:06x}", a); }
    println!();
    print!("u32 {}:", "{:#06x}");
    for a in ends { print!(" {:#06x}", a); }
    println!();
    print!("u32 {}:", "{:^18x}|");
    for a in ends { print!(" {:^18x}|", a); }
    println!();
    print!("u32 {}:", "{:018x}");
    for a in ends { print!(" {:018x}", a); }
    println!();
    print!("u32 {}:", "{:#020X}");
    for a in ends { print!(" {:#020X}", a); }
    println!();
    print!("u32 {}:", "{:e}");
    for a in ends { print!(" {:e}", a); }
    println!();
    print!("u32 {}:", "{:12e}|");
    for a in ends { print!(" {:12e}|", a); }
    println!();
    print!("u32 {}:", "{:<12e}|");
    for a in ends { print!(" {:<12e}|", a); }
    println!();
    print!("u32 {}:", "{:012e}");
    for a in ends { print!(" {:012e}", a); }
    println!();
    print!("u32 {}:", "{:+e}");
    for a in ends { print!(" {:+e}", a); }
    println!();
    print!("u32 {}:", "{:+}");
    for a in ends { print!(" {:+}", a); }
    println!();
    print!("u32 {}:", "{:+06}");
    for a in ends { print!(" {:+06}", a); }
    println!();
    print!("u32 {}:", "{:024}");
    for a in ends { print!(" {:024}", a); }
    println!();
}

fn of_i64() {
    let ends: [i64; 7] = [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX];
    print!("i64 {}:", "{:b}");
    for a in ends { print!(" {:b}", a); }
    println!();
    print!("i64 {}:", "{:o}");
    for a in ends { print!(" {:o}", a); }
    println!();
    print!("i64 {}:", "{:x}");
    for a in ends { print!(" {:x}", a); }
    println!();
    print!("i64 {}:", "{:X}");
    for a in ends { print!(" {:X}", a); }
    println!();
    print!("i64 {}:", "{:#b}");
    for a in ends { print!(" {:#b}", a); }
    println!();
    print!("i64 {}:", "{:#o}");
    for a in ends { print!(" {:#o}", a); }
    println!();
    print!("i64 {}:", "{:#x}");
    for a in ends { print!(" {:#x}", a); }
    println!();
    print!("i64 {}:", "{:#X}");
    for a in ends { print!(" {:#X}", a); }
    println!();
    print!("i64 {}:", "{:09b}");
    for a in ends { print!(" {:09b}", a); }
    println!();
    print!("i64 {}:", "{:#011b}");
    for a in ends { print!(" {:#011b}", a); }
    println!();
    print!("i64 {}:", "{:<20b}|");
    for a in ends { print!(" {:<20b}|", a); }
    println!();
    print!("i64 {}:", "{:^20b}|");
    for a in ends { print!(" {:^20b}|", a); }
    println!();
    print!("i64 {}:", "{:_>20b}|");
    for a in ends { print!(" {:_>20b}|", a); }
    println!();
    print!("i64 {}:", "{:066b}");
    for a in ends { print!(" {:066b}", a); }
    println!();
    print!("i64 {}:", "{:#70b}");
    for a in ends { print!(" {:#70b}", a); }
    println!();
    print!("i64 {}:", "{:06o}");
    for a in ends { print!(" {:06o}", a); }
    println!();
    print!("i64 {}:", "{:#08o}");
    for a in ends { print!(" {:#08o}", a); }
    println!();
    print!("i64 {}:", "{:^24o}|");
    for a in ends { print!(" {:^24o}|", a); }
    println!();
    print!("i64 {}:", "{:024o}");
    for a in ends { print!(" {:024o}", a); }
    println!();
    print!("i64 {}:", "{:06x}");
    for a in ends { print!(" {:06x}", a); }
    println!();
    print!("i64 {}:", "{:#06x}");
    for a in ends { print!(" {:#06x}", a); }
    println!();
    print!("i64 {}:", "{:^18x}|");
    for a in ends { print!(" {:^18x}|", a); }
    println!();
    print!("i64 {}:", "{:018x}");
    for a in ends { print!(" {:018x}", a); }
    println!();
    print!("i64 {}:", "{:#020X}");
    for a in ends { print!(" {:#020X}", a); }
    println!();
    print!("i64 {}:", "{:e}");
    for a in ends { print!(" {:e}", a); }
    println!();
    print!("i64 {}:", "{:12e}|");
    for a in ends { print!(" {:12e}|", a); }
    println!();
    print!("i64 {}:", "{:<12e}|");
    for a in ends { print!(" {:<12e}|", a); }
    println!();
    print!("i64 {}:", "{:012e}");
    for a in ends { print!(" {:012e}", a); }
    println!();
    print!("i64 {}:", "{:+e}");
    for a in ends { print!(" {:+e}", a); }
    println!();
    print!("i64 {}:", "{:+}");
    for a in ends { print!(" {:+}", a); }
    println!();
    print!("i64 {}:", "{:+06}");
    for a in ends { print!(" {:+06}", a); }
    println!();
    print!("i64 {}:", "{:024}");
    for a in ends { print!(" {:024}", a); }
    println!();
}

fn of_u64() {
    let ends: [u64; 7] = [0, 1, 2, u64::MAX / 2, u64::MAX / 2 + 1, u64::MAX - 1, u64::MAX];
    print!("u64 {}:", "{:b}");
    for a in ends { print!(" {:b}", a); }
    println!();
    print!("u64 {}:", "{:o}");
    for a in ends { print!(" {:o}", a); }
    println!();
    print!("u64 {}:", "{:x}");
    for a in ends { print!(" {:x}", a); }
    println!();
    print!("u64 {}:", "{:X}");
    for a in ends { print!(" {:X}", a); }
    println!();
    print!("u64 {}:", "{:#b}");
    for a in ends { print!(" {:#b}", a); }
    println!();
    print!("u64 {}:", "{:#o}");
    for a in ends { print!(" {:#o}", a); }
    println!();
    print!("u64 {}:", "{:#x}");
    for a in ends { print!(" {:#x}", a); }
    println!();
    print!("u64 {}:", "{:#X}");
    for a in ends { print!(" {:#X}", a); }
    println!();
    print!("u64 {}:", "{:09b}");
    for a in ends { print!(" {:09b}", a); }
    println!();
    print!("u64 {}:", "{:#011b}");
    for a in ends { print!(" {:#011b}", a); }
    println!();
    print!("u64 {}:", "{:<20b}|");
    for a in ends { print!(" {:<20b}|", a); }
    println!();
    print!("u64 {}:", "{:^20b}|");
    for a in ends { print!(" {:^20b}|", a); }
    println!();
    print!("u64 {}:", "{:_>20b}|");
    for a in ends { print!(" {:_>20b}|", a); }
    println!();
    print!("u64 {}:", "{:066b}");
    for a in ends { print!(" {:066b}", a); }
    println!();
    print!("u64 {}:", "{:#70b}");
    for a in ends { print!(" {:#70b}", a); }
    println!();
    print!("u64 {}:", "{:06o}");
    for a in ends { print!(" {:06o}", a); }
    println!();
    print!("u64 {}:", "{:#08o}");
    for a in ends { print!(" {:#08o}", a); }
    println!();
    print!("u64 {}:", "{:^24o}|");
    for a in ends { print!(" {:^24o}|", a); }
    println!();
    print!("u64 {}:", "{:024o}");
    for a in ends { print!(" {:024o}", a); }
    println!();
    print!("u64 {}:", "{:06x}");
    for a in ends { print!(" {:06x}", a); }
    println!();
    print!("u64 {}:", "{:#06x}");
    for a in ends { print!(" {:#06x}", a); }
    println!();
    print!("u64 {}:", "{:^18x}|");
    for a in ends { print!(" {:^18x}|", a); }
    println!();
    print!("u64 {}:", "{:018x}");
    for a in ends { print!(" {:018x}", a); }
    println!();
    print!("u64 {}:", "{:#020X}");
    for a in ends { print!(" {:#020X}", a); }
    println!();
    print!("u64 {}:", "{:e}");
    for a in ends { print!(" {:e}", a); }
    println!();
    print!("u64 {}:", "{:12e}|");
    for a in ends { print!(" {:12e}|", a); }
    println!();
    print!("u64 {}:", "{:<12e}|");
    for a in ends { print!(" {:<12e}|", a); }
    println!();
    print!("u64 {}:", "{:012e}");
    for a in ends { print!(" {:012e}", a); }
    println!();
    print!("u64 {}:", "{:+e}");
    for a in ends { print!(" {:+e}", a); }
    println!();
    print!("u64 {}:", "{:+}");
    for a in ends { print!(" {:+}", a); }
    println!();
    print!("u64 {}:", "{:+06}");
    for a in ends { print!(" {:+06}", a); }
    println!();
    print!("u64 {}:", "{:024}");
    for a in ends { print!(" {:024}", a); }
    println!();
}
