use std::convert::TryInto;
use std::convert::TryFrom;
struct Buf { data: Vec<u8>, pos: u32 }
impl Buf {
    fn byte(&mut self, n: i32) { self.data.push(n.try_into().unwrap_or(255)); self.pos += u32::try_from(self.data.len()).unwrap_or(0); }
    fn at(&self, i: i64) -> Option<u8> { let i: usize = i.try_into().ok()?; self.data.get(i).copied() }
    fn len16(&self) -> u16 { self.data.len().try_into().unwrap_or(u16::MAX) }

}
fn offset(base: usize, by: i32) -> Option<usize> { if by < 0 { base.checked_sub(by.unsigned_abs() as usize) } else { base.checked_add(by.try_into().ok()?) } }
fn neighbours(r: usize, c: usize, h: usize, w: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (dr, dc) in [(-1i32, 0i32), (0, 1), (1, 0), (0, -1)] {
        let (Ok(nr), Ok(nc)) = (usize::try_from(r as i32 + dr), usize::try_from(c as i32 + dc)) else { continue };
        if nr < h && nc < w { out.push((nr, nc)); }
    }
    out
}
fn narrow(v: &[i64]) -> Result<Vec<i16>, std::num::TryFromIntError> { v.iter().map(|&x| x.try_into()).collect() }
fn sum(v: &[i64]) -> Result<u8, Box<dyn std::error::Error>> { let mut t = 0u8; for &x in v { let y: u8 = x.try_into()?; t = t.checked_add(y).ok_or("too much")?; } Ok(t) }
fn main() {
    let mut b = Buf { data: vec![], pos: 0 };
    for n in [1, 300, -1, 255] { b.byte(n); }
    println!("{:?} {} {:?} {:?} {:?} {}", b.data, b.pos, b.at(1), b.at(-1), b.at(9), b.len16());
    println!("{:?} {:?} {:?}", offset(5, -6), offset(5, -5), offset(5, 6));
    println!("{:?}", neighbours(0, 0, 2, 2));
    println!("{:?} {:?}", narrow(&[1, -5]), narrow(&[1, 40000]));
    for v in [vec![1, 2], vec![200, 100], vec![300], vec![-1]] { match sum(&v) { Ok(n) => println!("{n}"), Err(e) => println!("{e}") } }
    let x = 5_000_000_000i64; let y = x.try_into().unwrap_or(7); println!("{y}"); let z: u32 = y; println!("{z}");
    let i = -1i32; let v = [10, 20]; println!("{:?}", v.get(usize::try_from(i).unwrap_or(1)));
    println!("{}", v[(i + 1).try_into().unwrap_or(1)]);
    let total: u64 = [1i64, -5, 7].iter().filter_map(|&x| u64::try_from(x).ok()).sum(); println!("{total}");
    let (a, b): (Vec<i64>, Vec<i64>) = [1i64, 300].iter().partition(|&&x| u8::try_from(x).is_ok()); println!("{a:?} {b:?}");
    let c: char = u8::try_from(65i32).map(char::from).unwrap_or('?'); println!("{c}");
    let d = u32::try_from(-1i32).map_err(|e| e.to_string()); println!("{d:?}");
    if let Ok(n) = i8::try_from(127u64) { println!("{}", n as i32 + 1); }
    println!("{:?}", i64::try_from(u64::MAX).unwrap_or(i64::MAX)); println!("{:?}", u64::try_from(i64::MIN).unwrap_or_default());
    println!("{}", i32::try_from("7".parse::<i64>().unwrap_or(0) * 1_000_000_000).unwrap_or(i32::MAX));
}

