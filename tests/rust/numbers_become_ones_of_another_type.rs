use std::collections::HashMap;
use std::convert::TryFrom;
use std::convert::TryInto;
#[derive(Debug, Clone, Copy, PartialEq)]
struct Celsius(f64);
#[derive(Debug, Clone, Copy, PartialEq)]
struct Even(u8);
impl From<i32> for Celsius { fn from(x: i32) -> Self { Celsius(x as f64) } }
impl TryFrom<i64> for Even { type Error = String; fn try_from(n: i64) -> Result<Self, String> { if n % 2 == 0 && n < 256 && n >= 0 { Ok(Even(n as u8)) } else { Err(format!("{n} is odd or out")) } } }

#[derive(Debug, Default, PartialEq)]
struct Totals { count: u8, sum: i64, mean: f32, best: Option<u16>, name: String }
fn half(x: u32) -> u32 { x / 2 }
fn sum_of<T: Into<i64>>(all: Vec<T>) -> i64 { all.into_iter().map(|x| x.into()).sum() }
fn main() {
    let a: u32 = 7u8.into(); let b: i64 = 7i32.into(); let c: f64 = 7i32.into(); let d: u64 = u64::from(7u32); let e: i128 = 7i64.into();
    println!("{a} {b} {c} {d} {e} {}", half(200u8.into()));
    let f: Celsius = 21.into(); let g = Celsius::from(5);
    println!("{f:?} {g:?}");
    let h: Result<Even, _> = 4i64.try_into(); let i: Result<Even, _> = 5i64.try_into(); let j = Even::try_from(300);
    println!("{h:?} {i:?} {j:?}");
    let k: u8 = h.unwrap().0;
    println!("{k}");
    println!("{:?} {:?}", Totals::default(), Totals { count: 1, ..Default::default() });
    let l: u8 = Default::default(); let m: Vec<u16> = Default::default(); let n: (u8, String, bool) = Default::default();
    println!("{l} {m:?} {n:?}");
    let o: Option<u8> = "300".parse().ok(); println!("{} {}", o.unwrap_or_default(), "12".parse::<u8>().unwrap_or_default());
    let p: u8 = "300".parse().unwrap_or_default(); let q: i16 = "-40000".parse().unwrap_or_default(); let r: f32 = "x".parse().unwrap_or_default();
    println!("{p} {q} {r}");
    println!("{} {}", sum_of(vec![1u8, 255]), sum_of(vec![-1i32, 5]));
    let v = [200u8, 100, 50];
    let s: u32 = v.iter().map(|&x| x as u32).sum(); let t: u32 = v.iter().map(|&x| u32::from(x)).sum(); let u: u64 = v.iter().map(|&x| x as u64).product();
    println!("{s} {t} {u}");
    let w: i32 = [1, 2, 3].iter().sum(); let x: f64 = [1.5, 2.5].iter().sum(); let y: f32 = [0.1f32, 0.2].iter().product();
    println!("{w} {x} {y}");
    let z: HashMap<String, u8> = vec![("a".to_string(), 1), ("b".to_string(), 2)].into_iter().collect();
    let mut keys: Vec<_> = z.into_iter().collect(); keys.sort(); println!("{keys:?}");
    println!("{:?} {:?} {:?}", u8::try_from(256), i8::try_from(-129i32), u64::try_from(-1i128));
    println!("{:?} {:?}", u32::try_from(1u128 << 40), i64::try_from(u64::MAX));
    println!("{}", u8::try_from(300i32).unwrap_or(u8::MAX));
    println!("{}", i32::try_from(3_000_000_000u32).unwrap_or_else(|e| { println!("{e}"); -1 }));
    println!("{}", u8::try_from(-1).map(|x| x as i32).unwrap_or(-2));
    let n: usize = 5; let m: i32 = n.try_into().unwrap(); let k = i32::try_from(n).expect("fits"); println!("{} {}", m - 10, k - 10);
    let big: u64 = 1 << 40; let small: Result<u32, _> = big.try_into(); println!("{small:?}");
    match u8::try_from(1000u16) { Ok(b) => println!("{b}"), Err(e) => println!("{e} / {e:?}") }
    let all: Result<Vec<u8>, _> = [1i32, 2, 300].iter().map(|&x| u8::try_from(x)).collect(); println!("{all:?}");
    let some: Vec<u8> = [1i32, 2, 300].iter().filter_map(|&x| u8::try_from(x).ok()).collect(); println!("{some:?}");
}

