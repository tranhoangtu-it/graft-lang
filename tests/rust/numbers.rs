use std::collections::{HashMap, HashSet, VecDeque, BinaryHeap};
use std::cmp::Reverse;
use std::io::{self, BufRead, Read, Write};

const FNV: u64 = 0xcbf29ce484222325;
const PRIME: u64 = 0x100000001b3;
const LOW: u32 = !0 >> 4;
const TABLE: [u32; 3] = [0xDEADBEEF, 1 << 31, u32::MAX];

struct Rng { state: u64 }

impl Rng {
    fn new(seed: u64) -> Self { Rng { state: seed } }
    fn next(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state
    }
    fn below(&mut self, n: u64) -> u64 { self.next() % n }
}

fn splitmix(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

fn fnv(s: &str) -> u64 {
    let mut h = FNV;
    for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(PRIME); }
    h
}

fn fnv32(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in s.as_bytes() { h ^= *b as u32; h = h.wrapping_mul(16777619); }
    h
}

fn djb(s: &str) -> u32 {
    s.bytes().fold(5381u32, |h, b| h.rotate_left(5).wrapping_add(h) ^ b as u32)
}

fn crc(data: &[u8]) -> u32 {
    let mut c = 0xFFFFFFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 { c = if c & 1 != 0 { (c >> 1) ^ 0xEDB88320 } else { c >> 1 }; }
    }
    !c
}

fn shorten(v: &[u8]) -> String { v.iter().map(|b| format!("{:02x}", b)).collect::<Vec<_>>().join("") }

fn main() {
    let mut r = Rng::new(88172645463325252);
    for _ in 0..3 { println!("{}", r.next()); }
    println!("{} {} {}", r.below(10), r.below(1000), r.next() as f64 / u64::MAX as f64);
    let mut s = 42u64;
    println!("{} {} {}", splitmix(&mut s), splitmix(&mut s), s);
    println!("{} {:x} {} {}", fnv("hello"), fnv("a longer text"), fnv32("hello"), djb("hello world"));
    println!("{:08x} {}", crc(b"123456789"), crc("abc".as_bytes()));
    println!("{} {:?}", LOW, TABLE);
    let i = 0usize;
    println!("{} {:?} {:?} {}", i.saturating_sub(1), i.checked_sub(1), 5usize.checked_sub(3), i.wrapping_sub(1));
    let v = vec![3u32, 1, 2];
    println!("{} {}", v.len().saturating_sub(5), v.iter().map(|x| x.pow(2)).sum::<u32>());
    let (a, b): (u8, u8) = (200, 100);
    println!("{:?} {:?} {} {} {}", a.checked_add(b), a.checked_sub(b), a.wrapping_add(b), a.saturating_add(b), b.saturating_sub(a));
    let (c, d): (i32, i32) = (i32::MAX, -7);
    println!("{} {} {:?} {} {} {}", c.wrapping_add(1), d >> 1, c.checked_mul(2), d.rem_euclid(3), d / 2, d % 2);
    println!("{} {} {} {} {}", -1i32 as u32, 300i32 as u8, -1i64 as u64, 3.99f64 as u8, -5.0f64 as u32);
    println!("{} {} {}", u64::MAX, u64::MAX / 3, u64::MAX % 1000);
    println!("{} {} {}", (1u64 << 63) > 5, u64::MAX > 1, (1u64 << 63) / 7);
    let mut big: Vec<u64> = vec![5, u64::MAX, 1 << 63, 0];
    big.sort();
    println!("{:?} {} {}", big, big.iter().max().unwrap(), big.iter().min().unwrap());
    println!("{:?} {:?} {:?} {:?}", "18446744073709551615".parse::<u64>(), "-5".parse::<usize>().is_err(), "300".parse::<u8>().is_err(), "-128".parse::<i8>());
    println!("{} {} {} {}", 1u32.leading_zeros(), 8u8.leading_zeros(), 0u16.trailing_zeros(), (-1i32).count_ones());
    println!("{:?} {:?}", u8::try_from(300i64).is_err(), u32::from_str_radix("ff", 16));
    let mut best = usize::MAX;
    for (k, x) in v.iter().enumerate() { if *x == 2 { best = best.min(k); } }
    println!("{}", best);
    let h: u64 = v.iter().fold(7, |h: u64, x| h.wrapping_mul(31).wrapping_add(*x as u64));
    println!("{} {}", h, h >> 3);
    let mut counts = [0u32; 26];
    for ch in "hello".chars() { counts[(ch as u8 - b'a') as usize] += 1; }
    println!("{:?}", counts.iter().filter(|&&c| c > 0).count());
    let m: HashMap<u32, usize> = v.iter().enumerate().map(|(i, x)| (*x, i)).collect();
    let mut keys: Vec<_> = m.into_iter().collect(); keys.sort();
    println!("{:?}", keys);
    println!("{}", shorten(&[1, 255, 16]));
    println!("{}", (0xF0u8 as i8) as i32);
    println!("{} {}", 10u64.pow(19), (10u64.pow(19) as f64) as u64);
    println!("{:>20}|{:<5}|{:05}", u64::MAX, 7u8, 42u32);
    let n: i128 = 170141183460469231731687303715884105727;
    println!("{} {}", n, (n % 1_000_000_007) as u64);
    println!("{}", (u64::MAX as u128 * 3) / 2);
    let mask = !0u32; let low = mask & !(0xFFu32 << 8);
    println!("{} {} {:b}", mask, low, 5u8);
    println!("[{:^9}] [{:*^9}] [{:-<6}] [{:=>6}] [{:^4}]", "mid", 42, "ab", 1.5, "long text");
    println!("{:#x} {:#010x} {:#b} {:08b} {:X} {:02X} {:o} {:+} {:+} {:+.2} {:+05}", 255, 255, 5, 5, 48879, 10, 8, 5, -5, 1.0, 42);
    println!("{:é^7}|{:ü<4}|{:→>5}", "ab", 'c', "x");
    println!("{:x} {:b}", -1i8, -2i16);
    let mut out = io::stdout().lock();
    writeln!(out, "{} {}", 1, "x").unwrap();
    write!(out, "{}\n", u16::MAX).unwrap();
    out.flush().unwrap();
}
