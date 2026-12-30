use std::convert::TryInto;
use std::convert::TryFrom;
fn takes(b: u8) -> u32 { b as u32 + 1 }
struct P { a: u8, b: i16 }
fn ret(n: i64) -> u16 { n.try_into().unwrap_or(u16::MAX) }
fn ret2(n: i64) -> u16 { n.try_into().unwrap_or(3) }
fn main() {
    for n in [300i64, -5, 0, 70000, 5_000_000_000, 12, i64::MIN, i64::MAX] {
        let a: u8 = n.try_into().unwrap_or(0);
        let b: u32 = n.try_into().unwrap_or(7);
        let c: i8 = n.try_into().unwrap_or(-1);
        let d: i32 = n.try_into().unwrap_or(1);
        let e: usize = n.try_into().unwrap_or(0);
        let f: u64 = n.try_into().unwrap_or(1);
        let g: u16 = n.try_into().unwrap_or_default();
        let h: u16 = n.try_into().unwrap_or_else(|_| 5);
        let j: i16 = match n.try_into() { Ok(x) => x, Err(_) => -9 };
        println!("{a} {b} {c} {d} {e} {f} {g} {h} {j}");
        println!("{} {} {}", takes(n.try_into().unwrap_or(0)), ret(n), ret2(n));
        let p = P { a: n.try_into().unwrap_or(1), b: n.try_into().unwrap_or(2) };
        println!("{} {}", p.a, p.b);
        let close = |n: i64| -> u8 { n.try_into().unwrap_or(4) };
        println!("{}", close(n));
        println!("{:?} {:?} {:?} {:?}", u8::try_from(n), i8::try_from(n), u32::try_from(n), usize::try_from(n));
        println!("{} {}", u8::try_from(n).unwrap_or(1), i32::try_from(n).unwrap_or(-1));
        let r: Result<i8, _> = n.try_into();
        println!("{r:?}");
        let k: i128 = n.into();
        println!("{k}");
        let l = n.try_into().unwrap_or(0);
        println!("{l}");
    }
    let v: Vec<u8> = [1i32, 300, -1].iter().map(|n| (*n).try_into().unwrap_or(0)).collect();
    println!("{v:?}");
    println!("{:?} {:?} {:?}", u32::try_from(-1i64), i8::try_from(200u8), usize::try_from(-1i32));
}

