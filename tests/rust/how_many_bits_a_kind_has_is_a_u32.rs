const WIDTH: u32 = u32::BITS;
const ROOM: usize = u64::BITS as usize;

fn main() {
    let a = [0u8; u8::BITS as usize];
    println!("{} {} {} {} {}", WIDTH, ROOM, a.len(), usize::BITS, i64::BITS);
    println!("{} {}", u32::BITS.min("-1".parse().unwrap_or(8)), u32::BITS > "-1".parse().unwrap_or(99));
    println!("{} {}", "-1".parse().unwrap_or(usize::BITS), "-7".parse().unwrap_or(i128::BITS));
    println!("{} {} {}", u8::BITS + u16::BITS, i128::BITS as i32 - 200, u32::BITS - 5u32.leading_zeros());
    println!("{} {}", 1u32 << (u32::BITS - 1), (u16::BITS as usize) * 2);
    println!("{:?} {:?} {:?}", 5u32.checked_shl(u32::BITS), u8::BITS.checked_sub(9), 1u8.checked_shl(7));
    println!("{} {}", 1u8.rotate_right(1), 0x1234u16.rotate_left(8));
}
