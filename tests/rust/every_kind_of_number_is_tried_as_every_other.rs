use std::convert::TryInto;
use std::convert::TryFrom;
fn take_u8(x: u8) -> u8 { x }
fn all_u8(x: u8) {
    let a: u8 = x.try_into().unwrap_or(1); let b = take_u8(x.try_into().unwrap_or(2)); let c: Result<u8, _> = x.try_into(); let d = u8::try_from(x).unwrap_or(3); let e: Vec<u8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u8 u8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u8);
    let a: u16 = x.try_into().unwrap_or(1); let b = take_u16(x.try_into().unwrap_or(2)); let c: Result<u16, _> = x.try_into(); let d = u16::try_from(x).unwrap_or(3); let e: Vec<u16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u8 u16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u16);
    let a: u32 = x.try_into().unwrap_or(1); let b = take_u32(x.try_into().unwrap_or(2)); let c: Result<u32, _> = x.try_into(); let d = u32::try_from(x).unwrap_or(3); let e: Vec<u32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u8 u32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u32);
    let a: u64 = x.try_into().unwrap_or(1); let b = take_u64(x.try_into().unwrap_or(2)); let c: Result<u64, _> = x.try_into(); let d = u64::try_from(x).unwrap_or(3); let e: Vec<u64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u8 u64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u64);
    let a: usize = x.try_into().unwrap_or(1); let b = take_usize(x.try_into().unwrap_or(2)); let c: Result<usize, _> = x.try_into(); let d = usize::try_from(x).unwrap_or(3); let e: Vec<usize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u8 usize {x}: {a} {b} {c:?} {d} {e:?} {}", x as usize);
    let a: i8 = x.try_into().unwrap_or(1); let b = take_i8(x.try_into().unwrap_or(2)); let c: Result<i8, _> = x.try_into(); let d = i8::try_from(x).unwrap_or(3); let e: Vec<i8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u8 i8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i8);
    let a: i16 = x.try_into().unwrap_or(1); let b = take_i16(x.try_into().unwrap_or(2)); let c: Result<i16, _> = x.try_into(); let d = i16::try_from(x).unwrap_or(3); let e: Vec<i16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u8 i16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i16);
    let a: i32 = x.try_into().unwrap_or(1); let b = take_i32(x.try_into().unwrap_or(2)); let c: Result<i32, _> = x.try_into(); let d = i32::try_from(x).unwrap_or(3); let e: Vec<i32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u8 i32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i32);
    let a: i64 = x.try_into().unwrap_or(1); let b = take_i64(x.try_into().unwrap_or(2)); let c: Result<i64, _> = x.try_into(); let d = i64::try_from(x).unwrap_or(3); let e: Vec<i64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u8 i64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i64);
    let a: isize = x.try_into().unwrap_or(1); let b = take_isize(x.try_into().unwrap_or(2)); let c: Result<isize, _> = x.try_into(); let d = isize::try_from(x).unwrap_or(3); let e: Vec<isize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u8 isize {x}: {a} {b} {c:?} {d} {e:?} {}", x as isize);
}
fn take_u16(x: u16) -> u16 { x }
fn all_u16(x: u16) {
    let a: u8 = x.try_into().unwrap_or(1); let b = take_u8(x.try_into().unwrap_or(2)); let c: Result<u8, _> = x.try_into(); let d = u8::try_from(x).unwrap_or(3); let e: Vec<u8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u16 u8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u8);
    let a: u16 = x.try_into().unwrap_or(1); let b = take_u16(x.try_into().unwrap_or(2)); let c: Result<u16, _> = x.try_into(); let d = u16::try_from(x).unwrap_or(3); let e: Vec<u16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u16 u16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u16);
    let a: u32 = x.try_into().unwrap_or(1); let b = take_u32(x.try_into().unwrap_or(2)); let c: Result<u32, _> = x.try_into(); let d = u32::try_from(x).unwrap_or(3); let e: Vec<u32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u16 u32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u32);
    let a: u64 = x.try_into().unwrap_or(1); let b = take_u64(x.try_into().unwrap_or(2)); let c: Result<u64, _> = x.try_into(); let d = u64::try_from(x).unwrap_or(3); let e: Vec<u64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u16 u64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u64);
    let a: usize = x.try_into().unwrap_or(1); let b = take_usize(x.try_into().unwrap_or(2)); let c: Result<usize, _> = x.try_into(); let d = usize::try_from(x).unwrap_or(3); let e: Vec<usize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u16 usize {x}: {a} {b} {c:?} {d} {e:?} {}", x as usize);
    let a: i8 = x.try_into().unwrap_or(1); let b = take_i8(x.try_into().unwrap_or(2)); let c: Result<i8, _> = x.try_into(); let d = i8::try_from(x).unwrap_or(3); let e: Vec<i8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u16 i8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i8);
    let a: i16 = x.try_into().unwrap_or(1); let b = take_i16(x.try_into().unwrap_or(2)); let c: Result<i16, _> = x.try_into(); let d = i16::try_from(x).unwrap_or(3); let e: Vec<i16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u16 i16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i16);
    let a: i32 = x.try_into().unwrap_or(1); let b = take_i32(x.try_into().unwrap_or(2)); let c: Result<i32, _> = x.try_into(); let d = i32::try_from(x).unwrap_or(3); let e: Vec<i32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u16 i32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i32);
    let a: i64 = x.try_into().unwrap_or(1); let b = take_i64(x.try_into().unwrap_or(2)); let c: Result<i64, _> = x.try_into(); let d = i64::try_from(x).unwrap_or(3); let e: Vec<i64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u16 i64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i64);
    let a: isize = x.try_into().unwrap_or(1); let b = take_isize(x.try_into().unwrap_or(2)); let c: Result<isize, _> = x.try_into(); let d = isize::try_from(x).unwrap_or(3); let e: Vec<isize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u16 isize {x}: {a} {b} {c:?} {d} {e:?} {}", x as isize);
}
fn take_u32(x: u32) -> u32 { x }
fn all_u32(x: u32) {
    let a: u8 = x.try_into().unwrap_or(1); let b = take_u8(x.try_into().unwrap_or(2)); let c: Result<u8, _> = x.try_into(); let d = u8::try_from(x).unwrap_or(3); let e: Vec<u8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u32 u8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u8);
    let a: u16 = x.try_into().unwrap_or(1); let b = take_u16(x.try_into().unwrap_or(2)); let c: Result<u16, _> = x.try_into(); let d = u16::try_from(x).unwrap_or(3); let e: Vec<u16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u32 u16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u16);
    let a: u32 = x.try_into().unwrap_or(1); let b = take_u32(x.try_into().unwrap_or(2)); let c: Result<u32, _> = x.try_into(); let d = u32::try_from(x).unwrap_or(3); let e: Vec<u32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u32 u32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u32);
    let a: u64 = x.try_into().unwrap_or(1); let b = take_u64(x.try_into().unwrap_or(2)); let c: Result<u64, _> = x.try_into(); let d = u64::try_from(x).unwrap_or(3); let e: Vec<u64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u32 u64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u64);
    let a: usize = x.try_into().unwrap_or(1); let b = take_usize(x.try_into().unwrap_or(2)); let c: Result<usize, _> = x.try_into(); let d = usize::try_from(x).unwrap_or(3); let e: Vec<usize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u32 usize {x}: {a} {b} {c:?} {d} {e:?} {}", x as usize);
    let a: i8 = x.try_into().unwrap_or(1); let b = take_i8(x.try_into().unwrap_or(2)); let c: Result<i8, _> = x.try_into(); let d = i8::try_from(x).unwrap_or(3); let e: Vec<i8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u32 i8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i8);
    let a: i16 = x.try_into().unwrap_or(1); let b = take_i16(x.try_into().unwrap_or(2)); let c: Result<i16, _> = x.try_into(); let d = i16::try_from(x).unwrap_or(3); let e: Vec<i16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u32 i16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i16);
    let a: i32 = x.try_into().unwrap_or(1); let b = take_i32(x.try_into().unwrap_or(2)); let c: Result<i32, _> = x.try_into(); let d = i32::try_from(x).unwrap_or(3); let e: Vec<i32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u32 i32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i32);
    let a: i64 = x.try_into().unwrap_or(1); let b = take_i64(x.try_into().unwrap_or(2)); let c: Result<i64, _> = x.try_into(); let d = i64::try_from(x).unwrap_or(3); let e: Vec<i64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u32 i64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i64);
    let a: isize = x.try_into().unwrap_or(1); let b = take_isize(x.try_into().unwrap_or(2)); let c: Result<isize, _> = x.try_into(); let d = isize::try_from(x).unwrap_or(3); let e: Vec<isize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u32 isize {x}: {a} {b} {c:?} {d} {e:?} {}", x as isize);
}
fn take_u64(x: u64) -> u64 { x }
fn all_u64(x: u64) {
    let a: u8 = x.try_into().unwrap_or(1); let b = take_u8(x.try_into().unwrap_or(2)); let c: Result<u8, _> = x.try_into(); let d = u8::try_from(x).unwrap_or(3); let e: Vec<u8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u64 u8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u8);
    let a: u16 = x.try_into().unwrap_or(1); let b = take_u16(x.try_into().unwrap_or(2)); let c: Result<u16, _> = x.try_into(); let d = u16::try_from(x).unwrap_or(3); let e: Vec<u16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u64 u16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u16);
    let a: u32 = x.try_into().unwrap_or(1); let b = take_u32(x.try_into().unwrap_or(2)); let c: Result<u32, _> = x.try_into(); let d = u32::try_from(x).unwrap_or(3); let e: Vec<u32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u64 u32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u32);
    let a: u64 = x.try_into().unwrap_or(1); let b = take_u64(x.try_into().unwrap_or(2)); let c: Result<u64, _> = x.try_into(); let d = u64::try_from(x).unwrap_or(3); let e: Vec<u64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u64 u64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u64);
    let a: usize = x.try_into().unwrap_or(1); let b = take_usize(x.try_into().unwrap_or(2)); let c: Result<usize, _> = x.try_into(); let d = usize::try_from(x).unwrap_or(3); let e: Vec<usize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u64 usize {x}: {a} {b} {c:?} {d} {e:?} {}", x as usize);
    let a: i8 = x.try_into().unwrap_or(1); let b = take_i8(x.try_into().unwrap_or(2)); let c: Result<i8, _> = x.try_into(); let d = i8::try_from(x).unwrap_or(3); let e: Vec<i8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u64 i8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i8);
    let a: i16 = x.try_into().unwrap_or(1); let b = take_i16(x.try_into().unwrap_or(2)); let c: Result<i16, _> = x.try_into(); let d = i16::try_from(x).unwrap_or(3); let e: Vec<i16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u64 i16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i16);
    let a: i32 = x.try_into().unwrap_or(1); let b = take_i32(x.try_into().unwrap_or(2)); let c: Result<i32, _> = x.try_into(); let d = i32::try_from(x).unwrap_or(3); let e: Vec<i32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u64 i32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i32);
    let a: i64 = x.try_into().unwrap_or(1); let b = take_i64(x.try_into().unwrap_or(2)); let c: Result<i64, _> = x.try_into(); let d = i64::try_from(x).unwrap_or(3); let e: Vec<i64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u64 i64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i64);
    let a: isize = x.try_into().unwrap_or(1); let b = take_isize(x.try_into().unwrap_or(2)); let c: Result<isize, _> = x.try_into(); let d = isize::try_from(x).unwrap_or(3); let e: Vec<isize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("u64 isize {x}: {a} {b} {c:?} {d} {e:?} {}", x as isize);
}
fn take_usize(x: usize) -> usize { x }
fn all_usize(x: usize) {
    let a: u8 = x.try_into().unwrap_or(1); let b = take_u8(x.try_into().unwrap_or(2)); let c: Result<u8, _> = x.try_into(); let d = u8::try_from(x).unwrap_or(3); let e: Vec<u8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("usize u8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u8);
    let a: u16 = x.try_into().unwrap_or(1); let b = take_u16(x.try_into().unwrap_or(2)); let c: Result<u16, _> = x.try_into(); let d = u16::try_from(x).unwrap_or(3); let e: Vec<u16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("usize u16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u16);
    let a: u32 = x.try_into().unwrap_or(1); let b = take_u32(x.try_into().unwrap_or(2)); let c: Result<u32, _> = x.try_into(); let d = u32::try_from(x).unwrap_or(3); let e: Vec<u32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("usize u32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u32);
    let a: u64 = x.try_into().unwrap_or(1); let b = take_u64(x.try_into().unwrap_or(2)); let c: Result<u64, _> = x.try_into(); let d = u64::try_from(x).unwrap_or(3); let e: Vec<u64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("usize u64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u64);
    let a: usize = x.try_into().unwrap_or(1); let b = take_usize(x.try_into().unwrap_or(2)); let c: Result<usize, _> = x.try_into(); let d = usize::try_from(x).unwrap_or(3); let e: Vec<usize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("usize usize {x}: {a} {b} {c:?} {d} {e:?} {}", x as usize);
    let a: i8 = x.try_into().unwrap_or(1); let b = take_i8(x.try_into().unwrap_or(2)); let c: Result<i8, _> = x.try_into(); let d = i8::try_from(x).unwrap_or(3); let e: Vec<i8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("usize i8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i8);
    let a: i16 = x.try_into().unwrap_or(1); let b = take_i16(x.try_into().unwrap_or(2)); let c: Result<i16, _> = x.try_into(); let d = i16::try_from(x).unwrap_or(3); let e: Vec<i16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("usize i16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i16);
    let a: i32 = x.try_into().unwrap_or(1); let b = take_i32(x.try_into().unwrap_or(2)); let c: Result<i32, _> = x.try_into(); let d = i32::try_from(x).unwrap_or(3); let e: Vec<i32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("usize i32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i32);
    let a: i64 = x.try_into().unwrap_or(1); let b = take_i64(x.try_into().unwrap_or(2)); let c: Result<i64, _> = x.try_into(); let d = i64::try_from(x).unwrap_or(3); let e: Vec<i64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("usize i64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i64);
    let a: isize = x.try_into().unwrap_or(1); let b = take_isize(x.try_into().unwrap_or(2)); let c: Result<isize, _> = x.try_into(); let d = isize::try_from(x).unwrap_or(3); let e: Vec<isize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("usize isize {x}: {a} {b} {c:?} {d} {e:?} {}", x as isize);
}
fn take_i8(x: i8) -> i8 { x }
fn all_i8(x: i8) {
    let a: u8 = x.try_into().unwrap_or(1); let b = take_u8(x.try_into().unwrap_or(2)); let c: Result<u8, _> = x.try_into(); let d = u8::try_from(x).unwrap_or(3); let e: Vec<u8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i8 u8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u8);
    let a: u16 = x.try_into().unwrap_or(1); let b = take_u16(x.try_into().unwrap_or(2)); let c: Result<u16, _> = x.try_into(); let d = u16::try_from(x).unwrap_or(3); let e: Vec<u16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i8 u16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u16);
    let a: u32 = x.try_into().unwrap_or(1); let b = take_u32(x.try_into().unwrap_or(2)); let c: Result<u32, _> = x.try_into(); let d = u32::try_from(x).unwrap_or(3); let e: Vec<u32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i8 u32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u32);
    let a: u64 = x.try_into().unwrap_or(1); let b = take_u64(x.try_into().unwrap_or(2)); let c: Result<u64, _> = x.try_into(); let d = u64::try_from(x).unwrap_or(3); let e: Vec<u64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i8 u64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u64);
    let a: usize = x.try_into().unwrap_or(1); let b = take_usize(x.try_into().unwrap_or(2)); let c: Result<usize, _> = x.try_into(); let d = usize::try_from(x).unwrap_or(3); let e: Vec<usize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i8 usize {x}: {a} {b} {c:?} {d} {e:?} {}", x as usize);
    let a: i8 = x.try_into().unwrap_or(1); let b = take_i8(x.try_into().unwrap_or(2)); let c: Result<i8, _> = x.try_into(); let d = i8::try_from(x).unwrap_or(3); let e: Vec<i8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i8 i8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i8);
    let a: i16 = x.try_into().unwrap_or(1); let b = take_i16(x.try_into().unwrap_or(2)); let c: Result<i16, _> = x.try_into(); let d = i16::try_from(x).unwrap_or(3); let e: Vec<i16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i8 i16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i16);
    let a: i32 = x.try_into().unwrap_or(1); let b = take_i32(x.try_into().unwrap_or(2)); let c: Result<i32, _> = x.try_into(); let d = i32::try_from(x).unwrap_or(3); let e: Vec<i32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i8 i32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i32);
    let a: i64 = x.try_into().unwrap_or(1); let b = take_i64(x.try_into().unwrap_or(2)); let c: Result<i64, _> = x.try_into(); let d = i64::try_from(x).unwrap_or(3); let e: Vec<i64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i8 i64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i64);
    let a: isize = x.try_into().unwrap_or(1); let b = take_isize(x.try_into().unwrap_or(2)); let c: Result<isize, _> = x.try_into(); let d = isize::try_from(x).unwrap_or(3); let e: Vec<isize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i8 isize {x}: {a} {b} {c:?} {d} {e:?} {}", x as isize);
}
fn take_i16(x: i16) -> i16 { x }
fn all_i16(x: i16) {
    let a: u8 = x.try_into().unwrap_or(1); let b = take_u8(x.try_into().unwrap_or(2)); let c: Result<u8, _> = x.try_into(); let d = u8::try_from(x).unwrap_or(3); let e: Vec<u8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i16 u8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u8);
    let a: u16 = x.try_into().unwrap_or(1); let b = take_u16(x.try_into().unwrap_or(2)); let c: Result<u16, _> = x.try_into(); let d = u16::try_from(x).unwrap_or(3); let e: Vec<u16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i16 u16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u16);
    let a: u32 = x.try_into().unwrap_or(1); let b = take_u32(x.try_into().unwrap_or(2)); let c: Result<u32, _> = x.try_into(); let d = u32::try_from(x).unwrap_or(3); let e: Vec<u32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i16 u32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u32);
    let a: u64 = x.try_into().unwrap_or(1); let b = take_u64(x.try_into().unwrap_or(2)); let c: Result<u64, _> = x.try_into(); let d = u64::try_from(x).unwrap_or(3); let e: Vec<u64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i16 u64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u64);
    let a: usize = x.try_into().unwrap_or(1); let b = take_usize(x.try_into().unwrap_or(2)); let c: Result<usize, _> = x.try_into(); let d = usize::try_from(x).unwrap_or(3); let e: Vec<usize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i16 usize {x}: {a} {b} {c:?} {d} {e:?} {}", x as usize);
    let a: i8 = x.try_into().unwrap_or(1); let b = take_i8(x.try_into().unwrap_or(2)); let c: Result<i8, _> = x.try_into(); let d = i8::try_from(x).unwrap_or(3); let e: Vec<i8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i16 i8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i8);
    let a: i16 = x.try_into().unwrap_or(1); let b = take_i16(x.try_into().unwrap_or(2)); let c: Result<i16, _> = x.try_into(); let d = i16::try_from(x).unwrap_or(3); let e: Vec<i16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i16 i16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i16);
    let a: i32 = x.try_into().unwrap_or(1); let b = take_i32(x.try_into().unwrap_or(2)); let c: Result<i32, _> = x.try_into(); let d = i32::try_from(x).unwrap_or(3); let e: Vec<i32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i16 i32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i32);
    let a: i64 = x.try_into().unwrap_or(1); let b = take_i64(x.try_into().unwrap_or(2)); let c: Result<i64, _> = x.try_into(); let d = i64::try_from(x).unwrap_or(3); let e: Vec<i64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i16 i64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i64);
    let a: isize = x.try_into().unwrap_or(1); let b = take_isize(x.try_into().unwrap_or(2)); let c: Result<isize, _> = x.try_into(); let d = isize::try_from(x).unwrap_or(3); let e: Vec<isize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i16 isize {x}: {a} {b} {c:?} {d} {e:?} {}", x as isize);
}
fn take_i32(x: i32) -> i32 { x }
fn all_i32(x: i32) {
    let a: u8 = x.try_into().unwrap_or(1); let b = take_u8(x.try_into().unwrap_or(2)); let c: Result<u8, _> = x.try_into(); let d = u8::try_from(x).unwrap_or(3); let e: Vec<u8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i32 u8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u8);
    let a: u16 = x.try_into().unwrap_or(1); let b = take_u16(x.try_into().unwrap_or(2)); let c: Result<u16, _> = x.try_into(); let d = u16::try_from(x).unwrap_or(3); let e: Vec<u16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i32 u16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u16);
    let a: u32 = x.try_into().unwrap_or(1); let b = take_u32(x.try_into().unwrap_or(2)); let c: Result<u32, _> = x.try_into(); let d = u32::try_from(x).unwrap_or(3); let e: Vec<u32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i32 u32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u32);
    let a: u64 = x.try_into().unwrap_or(1); let b = take_u64(x.try_into().unwrap_or(2)); let c: Result<u64, _> = x.try_into(); let d = u64::try_from(x).unwrap_or(3); let e: Vec<u64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i32 u64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u64);
    let a: usize = x.try_into().unwrap_or(1); let b = take_usize(x.try_into().unwrap_or(2)); let c: Result<usize, _> = x.try_into(); let d = usize::try_from(x).unwrap_or(3); let e: Vec<usize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i32 usize {x}: {a} {b} {c:?} {d} {e:?} {}", x as usize);
    let a: i8 = x.try_into().unwrap_or(1); let b = take_i8(x.try_into().unwrap_or(2)); let c: Result<i8, _> = x.try_into(); let d = i8::try_from(x).unwrap_or(3); let e: Vec<i8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i32 i8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i8);
    let a: i16 = x.try_into().unwrap_or(1); let b = take_i16(x.try_into().unwrap_or(2)); let c: Result<i16, _> = x.try_into(); let d = i16::try_from(x).unwrap_or(3); let e: Vec<i16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i32 i16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i16);
    let a: i32 = x.try_into().unwrap_or(1); let b = take_i32(x.try_into().unwrap_or(2)); let c: Result<i32, _> = x.try_into(); let d = i32::try_from(x).unwrap_or(3); let e: Vec<i32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i32 i32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i32);
    let a: i64 = x.try_into().unwrap_or(1); let b = take_i64(x.try_into().unwrap_or(2)); let c: Result<i64, _> = x.try_into(); let d = i64::try_from(x).unwrap_or(3); let e: Vec<i64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i32 i64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i64);
    let a: isize = x.try_into().unwrap_or(1); let b = take_isize(x.try_into().unwrap_or(2)); let c: Result<isize, _> = x.try_into(); let d = isize::try_from(x).unwrap_or(3); let e: Vec<isize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i32 isize {x}: {a} {b} {c:?} {d} {e:?} {}", x as isize);
}
fn take_i64(x: i64) -> i64 { x }
fn all_i64(x: i64) {
    let a: u8 = x.try_into().unwrap_or(1); let b = take_u8(x.try_into().unwrap_or(2)); let c: Result<u8, _> = x.try_into(); let d = u8::try_from(x).unwrap_or(3); let e: Vec<u8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i64 u8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u8);
    let a: u16 = x.try_into().unwrap_or(1); let b = take_u16(x.try_into().unwrap_or(2)); let c: Result<u16, _> = x.try_into(); let d = u16::try_from(x).unwrap_or(3); let e: Vec<u16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i64 u16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u16);
    let a: u32 = x.try_into().unwrap_or(1); let b = take_u32(x.try_into().unwrap_or(2)); let c: Result<u32, _> = x.try_into(); let d = u32::try_from(x).unwrap_or(3); let e: Vec<u32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i64 u32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u32);
    let a: u64 = x.try_into().unwrap_or(1); let b = take_u64(x.try_into().unwrap_or(2)); let c: Result<u64, _> = x.try_into(); let d = u64::try_from(x).unwrap_or(3); let e: Vec<u64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i64 u64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u64);
    let a: usize = x.try_into().unwrap_or(1); let b = take_usize(x.try_into().unwrap_or(2)); let c: Result<usize, _> = x.try_into(); let d = usize::try_from(x).unwrap_or(3); let e: Vec<usize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i64 usize {x}: {a} {b} {c:?} {d} {e:?} {}", x as usize);
    let a: i8 = x.try_into().unwrap_or(1); let b = take_i8(x.try_into().unwrap_or(2)); let c: Result<i8, _> = x.try_into(); let d = i8::try_from(x).unwrap_or(3); let e: Vec<i8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i64 i8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i8);
    let a: i16 = x.try_into().unwrap_or(1); let b = take_i16(x.try_into().unwrap_or(2)); let c: Result<i16, _> = x.try_into(); let d = i16::try_from(x).unwrap_or(3); let e: Vec<i16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i64 i16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i16);
    let a: i32 = x.try_into().unwrap_or(1); let b = take_i32(x.try_into().unwrap_or(2)); let c: Result<i32, _> = x.try_into(); let d = i32::try_from(x).unwrap_or(3); let e: Vec<i32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i64 i32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i32);
    let a: i64 = x.try_into().unwrap_or(1); let b = take_i64(x.try_into().unwrap_or(2)); let c: Result<i64, _> = x.try_into(); let d = i64::try_from(x).unwrap_or(3); let e: Vec<i64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i64 i64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i64);
    let a: isize = x.try_into().unwrap_or(1); let b = take_isize(x.try_into().unwrap_or(2)); let c: Result<isize, _> = x.try_into(); let d = isize::try_from(x).unwrap_or(3); let e: Vec<isize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("i64 isize {x}: {a} {b} {c:?} {d} {e:?} {}", x as isize);
}
fn take_isize(x: isize) -> isize { x }
fn all_isize(x: isize) {
    let a: u8 = x.try_into().unwrap_or(1); let b = take_u8(x.try_into().unwrap_or(2)); let c: Result<u8, _> = x.try_into(); let d = u8::try_from(x).unwrap_or(3); let e: Vec<u8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("isize u8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u8);
    let a: u16 = x.try_into().unwrap_or(1); let b = take_u16(x.try_into().unwrap_or(2)); let c: Result<u16, _> = x.try_into(); let d = u16::try_from(x).unwrap_or(3); let e: Vec<u16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("isize u16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u16);
    let a: u32 = x.try_into().unwrap_or(1); let b = take_u32(x.try_into().unwrap_or(2)); let c: Result<u32, _> = x.try_into(); let d = u32::try_from(x).unwrap_or(3); let e: Vec<u32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("isize u32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u32);
    let a: u64 = x.try_into().unwrap_or(1); let b = take_u64(x.try_into().unwrap_or(2)); let c: Result<u64, _> = x.try_into(); let d = u64::try_from(x).unwrap_or(3); let e: Vec<u64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("isize u64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as u64);
    let a: usize = x.try_into().unwrap_or(1); let b = take_usize(x.try_into().unwrap_or(2)); let c: Result<usize, _> = x.try_into(); let d = usize::try_from(x).unwrap_or(3); let e: Vec<usize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("isize usize {x}: {a} {b} {c:?} {d} {e:?} {}", x as usize);
    let a: i8 = x.try_into().unwrap_or(1); let b = take_i8(x.try_into().unwrap_or(2)); let c: Result<i8, _> = x.try_into(); let d = i8::try_from(x).unwrap_or(3); let e: Vec<i8> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("isize i8 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i8);
    let a: i16 = x.try_into().unwrap_or(1); let b = take_i16(x.try_into().unwrap_or(2)); let c: Result<i16, _> = x.try_into(); let d = i16::try_from(x).unwrap_or(3); let e: Vec<i16> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("isize i16 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i16);
    let a: i32 = x.try_into().unwrap_or(1); let b = take_i32(x.try_into().unwrap_or(2)); let c: Result<i32, _> = x.try_into(); let d = i32::try_from(x).unwrap_or(3); let e: Vec<i32> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("isize i32 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i32);
    let a: i64 = x.try_into().unwrap_or(1); let b = take_i64(x.try_into().unwrap_or(2)); let c: Result<i64, _> = x.try_into(); let d = i64::try_from(x).unwrap_or(3); let e: Vec<i64> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("isize i64 {x}: {a} {b} {c:?} {d} {e:?} {}", x as i64);
    let a: isize = x.try_into().unwrap_or(1); let b = take_isize(x.try_into().unwrap_or(2)); let c: Result<isize, _> = x.try_into(); let d = isize::try_from(x).unwrap_or(3); let e: Vec<isize> = [x].iter().map(|&y| y.try_into().unwrap_or(4)).collect();
    println!("isize isize {x}: {a} {b} {c:?} {d} {e:?} {}", x as isize);
}
fn main() {
    for x in [0,1,127,128,255] { all_u8(x); }
    for x in [0,255,256,32768,65535] { all_u16(x); }
    for x in [0,256,65536,2147483648,4294967295] { all_u32(x); }
    for x in [0u64,255,4294967296,9223372036854775807,9223372036854775809u64,18446744073709551615u64] { all_u64(x); }
    for x in [0,255,4294967296,9223372036854775807] { all_usize(x); }
    for x in [0,-1,127,-128] { all_i8(x); }
    for x in [0,-1,-129,255,32767,-32768] { all_i16(x); }
    for x in [0,-1,-32769,65536,2147483647,-2147483648] { all_i32(x); }
    for x in [0,-1,-2147483649,4294967296,9223372036854775807,-9223372036854775808] { all_i64(x); }
    for x in [0,-1,-2147483649,4294967296,9223372036854775807,-9223372036854775808] { all_isize(x); }
}




