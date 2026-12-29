use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};
use std::ops::{Add, Mul};

const P: u128 = 0x0000000001000000000000000000013B;
const OFFSET: u128 = 0x6c62272e07bb014262b821756295c58d;
const MASKS: [u128; 3] = [1 << 100, u128::MAX >> 3, !0];
const LOW: u128 = u64::MAX as u128;
const NEG: i128 = -(1 << 90) / 7;
static COUNTS: [i128; 2] = [i128::MIN, 5];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Id(u128);

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
struct Money { cents: i128, name: String, parts: Vec<u128> }

enum Atom { Set(u128), Char(u8), Pair { a: i128, b: Option<u128> } }

fn fnv(s: &str) -> u128 {
    let mut h = OFFSET;
    for b in s.bytes() { h = (h ^ b as u128).wrapping_mul(P); }
    h
}

fn mul_mod(a: u64, b: u64, m: u64) -> u64 { (a as u128 * b as u128 % m as u128) as u64 }
fn mul_mod2(a: u64, b: u64, m: u64) -> u64 { ((a as u128 * b as u128) % (m as u128)) as u64 }
fn signed_mod(a: i64, b: i64, m: i64) -> i64 { ((a as i128 * b as i128) % m as i128) as i64 }

fn total<T: Copy + Add<Output = T> + Mul<Output = T> + Default>(all: &[T]) -> T {
    let mut s = T::default();
    for x in all { s = s + *x * *x; }
    s
}

fn largest<T: PartialOrd + Copy>(all: &[T]) -> T {
    let mut m = all[0];
    for &x in all { if x > m { m = x; } }
    m
}

fn gcd(a: i128, b: i128) -> i128 { if b == 0 { a.abs() } else { gcd(b, a % b) } }

fn kind(n: u128) -> &'static str {
    match n {
        0 => "zero",
        1 | 2 => "small",
        3..=1000 => "some",
        18446744073709551616 => "two to the 64",
        0x1_0000_0000_0000_0001..=0xffff_ffff_ffff_ffff_ffff => "large",
        _ => "other",
    }
}

fn sign(n: i128) -> i32 { match n { -170141183460469231731687303715884105728..=-1 => -1, 0 => 0, _ => 1 } }

fn checked(a: u128, b: u128) -> Option<u128> { let c = a.checked_mul(b)?; c.checked_add(1) }

fn is_prime(n: u64) -> bool {
    if n < 2 { return false; }
    for p in [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        if n % p == 0 { return n == p; }
    }
    let (mut d, mut s) = (n - 1, 0);
    while d % 2 == 0 { d /= 2; s += 1; }
    'next: for a in [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        let mut x = 1u128;
        let mut base = a as u128;
        let mut e = d;
        let m = n as u128;
        while e > 0 { if e & 1 == 1 { x = x * base % m; } base = base * base % m; e >>= 1; }
        if x == 1 || x == m - 1 { continue; }
        for _ in 0..s - 1 { x = x * x % m; if x == m - 1 { continue 'next; } }
        return false;
    }
    true
}

fn main() {
    println!("{} {:032x} {:?}", P, OFFSET, MASKS);
    println!("{} {} {:?}", LOW, NEG, COUNTS);
    println!("{:032x} {:032x}", fnv(""), fnv("hello"));
    println!("{} {}", mul_mod(u64::MAX - 1, u64::MAX - 2, u64::MAX), mul_mod2(1 << 63, 3, (1 << 63) + 5));
    println!("{} {}", signed_mod(-7, 5, 3), signed_mod(i64::MIN, 3, 1_000_000_007));
    let mut ids: Vec<Id> = (0..5).map(|i| Id(fnv(&i.to_string()) >> 60)).collect();
    ids.sort();
    println!("{:?}", ids);
    ids.sort_by_key(|i| std::cmp::Reverse(i.0));
    println!("{:?} {:?}", ids[0], ids.iter().map(|i| i.0).max());
    let mut m: HashMap<u128, &str> = HashMap::new();
    m.insert(1 << 70, "a");
    m.insert(1 << 71, "b");
    println!("{:?} {:?} {}", m.get(&(1 << 70)), m.get(&3), m.contains_key(&(1u128 << 71)));
    let mut c: BTreeMap<i128, usize> = BTreeMap::new();
    for x in [5i128, -5, 5, i128::MIN, 0] { *c.entry(x).or_insert(0) += 1; }
    println!("{:?}", c);
    let mut sums: HashMap<String, u128> = HashMap::new();
    *sums.entry("x".to_string()).or_insert(0) += 1 << 80;
    *sums.entry("x".to_string()).or_default() += 5;
    println!("{:?}", sums);
    let s: HashSet<u128> = [1, 2, 1].into_iter().collect();
    let b: BTreeSet<u128> = [u128::MAX, 2, 1].into_iter().collect();
    println!("{} {:?}", s.len(), b);
    let mut h = BinaryHeap::new();
    h.push(3u128); h.push(1 << 90); h.push(4);
    println!("{:?} {:?}", h.pop(), h.peek());
    let mut q: VecDeque<u128> = VecDeque::new();
    q.push_back(1 << 65); q.push_front(2);
    println!("{:?} {:?}", q, q.iter().sum::<u128>());
    let money = Money { cents: -(1 << 100), name: "x".into(), parts: vec![1, 2, u128::MAX] };
    println!("{:?} {:?} {}", money, Money::default(), money.clone() == money);
    println!("{:#?}", money);
    println!("{} {} {}", total(&[1u128 << 40, 3, 5]), total(&[1i128, -3]), largest(&[1i128, -5, 7]));
    println!("{} {}", gcd(-(1 << 80), 6 << 40), gcd(48, 36));
    for n in [0, 1, 2, 5, 1000, 1 << 64, (1 << 64) + 9, u128::MAX] { print!("{} ", kind(n)); }
    println!("{} {} {}", sign(-3), sign(0), sign(9));
    println!("{:?} {:?}", checked(5, 6), checked(1 << 100, 1 << 100));
    for a in [Atom::Set(1 << 77), Atom::Char(b'x'), Atom::Pair { a: -1, b: Some(7) }] {
        match a {
            Atom::Set(s) if s & (1 << 77) != 0 => println!("set {}", s.count_ones()),
            Atom::Set(_) => println!("no"),
            Atom::Char(c) => println!("{}", c as char),
            Atom::Pair { a, b } => println!("{} {:?}", a, b),
        }
    }
    let n: u128 = 5;
    let mut t = 0;
    for i in 0..n { t += i * i; }
    println!("{}", t);
    for i in (1u128 << 64) - 2..=(1 << 64) + 1 { print!("{} ", i); }
    for i in -2..3i128 { print!("{} ", i); }
    for i in u128::MAX - 1..=u128::MAX { print!("{} ", i); }
    println!();
    let f: u128 = (1..=30).map(|x| x as u128).product();
    let g = (1..=25u32).fold(1u128, |a, x| a * x as u128);
    println!("{} {} {}", f, g, (1..=10).map(|x| x * x).sum::<u128>());
    println!("{:?} {:?}", u64::try_from(1u128 << 64).is_err(), u64::try_from(77u128));
    let small: Result<u32, _> = (1u128 << 32).try_into();
    let fits: u8 = 200u128.try_into().unwrap();
    println!("{:?} {} {}", small, fits, usize::try_from(9i128).unwrap());
    println!("{:?} {}", i128::try_from(u128::MAX).is_err(), u128::try_from(-1i32).is_err());
    println!("{} {}", u128::from(7u64) + u128::from(true), i128::from(-3i32));
    let w: u128 = 9u32.into();
    println!("{} {:?}", w, "340282366920938463463374607431768211456".parse::<u128>());
    println!("{:?} {:?} {:?}", "-5".parse::<u128>(), "".parse::<i128>(), "-170141183460469231731687303715884105728".parse::<i128>());
    println!("{:?} {:?}", u128::from_str_radix("ffffffffffffffffffff", 16), i128::from_str_radix("-1010", 2));
    println!("{}", is_prime(18446744073709551557) && !is_prime(18446744073709551556) && is_prime(1_000_000_007));
    let mut arr = [0u128; 4];
    arr[2] += 1 << 99; arr[2] >>= 3; arr[1] |= 5; arr[1] ^= 1; arr[3] -= 0; arr[2] *= 3; arr[2] %= 1_000_000_007;
    println!("{:?} {}", arr, arr.contains(&4));
    let mut grid = vec![vec![0u128; 3]; 2];
    grid[1][2] = u128::MAX; grid[1][2] /= 3; grid[0][0] <<= 1;
    println!("{:?}", grid);
    let mut x: i128 = -17;
    x /= 5; print!("{} ", x); x -= 4; x *= -(1 << 70); x <<= 2; x >>= 1; println!("{} {}", x, -x);
    let mut list = vec![0; 5];
    list[3] += 5u128; list[0] = 1 << 100;
    println!("{:?} {:?}", list, list.iter().position(|x| *x == 5));
    println!("{}", if x > 0 { 1 } else { 0u128 } + 5);
    let pair: (u128, i128) = (1 << 127, -1);
    let (p, r) = pair;
    println!("{} {} {}", p, r, p as i128 + r as i128 * 0);
    println!("{:?}", [3u128, 1, 2].iter().map(|v| v.pow(50)).collect::<Vec<_>>());
    println!("{:>8}|{:<8}|{:^8}|{:08}|{:+}", 5u128, -5i128, 5i128, -5i128, 5i128);
    println!("{:?} {:?}", u128::MAX.checked_shl(128), 1u128.checked_shl(127));
    println!("{}", (0..128).filter(|i| MASKS[1] >> i & 1 == 1).count());
    println!("{}", u128::BITS + i128::BITS);
    println!("{}", (12345678901234567890123u128 as f64) / 3.0);
    let mut digits = vec![]; let mut n = 98765432109876543210987654321u128;
    while n > 0 { digits.push((n % 10) as u8); n /= 10; }
    println!("{:?}", digits);
    names_of_types();
}

fn factorial(n: u128) -> u128 { (1..=n).product() }

fn fibonacci(n: usize) -> u128 {
    let mut d = vec![0; n + 1];
    d[1] = 1;
    for i in 2..=n { d[i] = d[i - 1] + d[i - 2]; }
    d[n]
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Fp(u128);
impl From<u128> for Fp { fn from(x: u128) -> Fp { Fp(x % 97) } }
impl std::ops::Mul<u128> for Fp { type Output = Fp; fn mul(self, o: u128) -> Fp { Fp(self.0 * o % 97) } }

type Word = u128;

fn names_of_types() {
    println!("{} {}", factorial(33), fibonacci(150));
    println!("{} {}", (1..=30).product::<u128>(), (1..=30).fold(1, |a, b| a * b as i128));
    println!("{} {} {}", u128::pow(2, 100), u128::max(3, 1 << 80), i128::min(-5, 1 << 80));
    println!("{:?} {:?} {:?}", Fp::from(1 << 100), Fp(5) * 40, u128::try_from(-5).is_err());
    println!("{} {}", 7 as Word * Word::MAX.count_ones() as Word, Word::default());
    println!("{:?}", [5i128, -4].iter().map(|x| x.abs()).fold(0, i128::max));
    let mut a = 1;
    for _ in 0..70 { a *= 3; }
    let b: u128 = a;
    let limit = 1 << 100;
    println!("{} {}", b, b < limit);
    let t = std::thread::spawn(move || (0..1000u128).map(|i| i << 60).sum::<u128>());
    println!("{}", t.join().unwrap());
    let add = |y: u128| y + b;
    println!("{} {}", add(1), 1u64 << 5u128);
    println!("{:?}", u128::cmp(&3, &(1 << 70)));
    println!("{:e} {}", 1u128 << 90, u128::MAX as f32);
}
