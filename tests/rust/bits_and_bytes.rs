struct BitSet { words: Vec<u64>, len: usize }
impl BitSet {
    fn new(len: usize) -> Self { BitSet { words: vec![0; (len + 63) / 64], len } }
    fn set(&mut self, i: usize) { assert!(i < self.len); self.words[i / 64] |= 1 << (i % 64); }
    fn clear(&mut self, i: usize) { self.words[i / 64] &= !(1u64 << (i % 64)); }
    fn get(&self, i: usize) -> bool { self.words[i >> 6] >> (i & 63) & 1 == 1 }
    fn count(&self) -> u32 { self.words.iter().map(|w| w.count_ones()).sum() }
    fn iter(&self) -> impl Iterator<Item = usize> + '_ { (0..self.len).filter(move |&i| self.get(i)) }
}
fn hash(s: &str) -> u32 { let mut h: u32 = 2166136261; for b in s.bytes() { h ^= b as u32; h = h.wrapping_mul(16777619); } h }
fn crc32(data: &[u8]) -> u32 { let mut crc = 0xFFFF_FFFFu32; for &b in data { crc ^= u32::from(b); for _ in 0..8 { crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 }; } } !crc }
struct Rng(u64);
impl Rng { fn next(&mut self) -> u64 { let mut x = self.0; x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.0 = x; x } fn range(&mut self, lo: i32, hi: i32) -> i32 { lo + (self.next() % (hi - lo) as u64) as i32 } }
fn gray(n: u8) -> u8 { n ^ (n >> 1) }
fn to_hex(b: &[u8]) -> String { b.iter().map(|x| format!("{:02x}", x)).collect() }
fn from_hex(s: &str) -> Option<Vec<u8>> { if s.len() % 2 != 0 { return None; } (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect() }
fn main() {
    let mut b = BitSet::new(130);
    for i in [1, 64, 65, 129] { b.set(i); }
    b.clear(65);
    println!("{} {:?} {}", b.count(), b.iter().collect::<Vec<_>>(), b.get(129));
    println!("{:08x} {:08x}", hash("hello"), crc32(b"123456789"));
    let mut r = Rng(42);
    println!("{:?}", (0..5).map(|_| r.range(-5, 6)).collect::<Vec<_>>());
    println!("{}", (0..8).map(|i| format!("{:03b}", gray(i))).collect::<Vec<_>>().join(" "));
    println!("{} {:?} {:?}", to_hex(&[0, 255, 16]), from_hex("00ff10"), from_hex("0g"));
    let x = 0b1010_1100u8;
    println!("{} {} {} {:#x} {:#o}", x.count_ones(), x.leading_zeros(), x.reverse_bits(), x, x);
    println!("{} {}", i32::from_str_radix("-7f", 16).unwrap(), u64::from_str_radix("1010", 2).unwrap());
    println!("{:?} {:?}", 200u8.checked_mul(2), 5u8.checked_sub(6));
}
