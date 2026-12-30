// Conversions that are named and not called, and those written with a trait or another name.
use std::convert::{TryFrom, TryInto};
use std::str::FromStr;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU8, AtomicUsize, Ordering};

type Port = u16;
type Byte = u8;

fn all<T>(texts: &[&str], read: fn(&str) -> Option<T>) -> Vec<Option<T>> {
    texts.iter().map(|t| read(t)).collect()
}

fn try_all(numbers: &[i32], make: fn(i32) -> Result<u8, std::num::TryFromIntError>) -> Vec<bool> {
    numbers.iter().map(|n| make(*n).is_ok()).collect()
}

fn main() {
    let fits: Result<Vec<u8>, _> = vec![1i32, 300].into_iter().map(u8::try_from).collect();
    println!("{} {fits:?}", fits.is_err());
    let all_fit: Result<Vec<u8>, _> = [1i64, 200].iter().copied().map(u8::try_from).collect();
    println!("{all_fit:?}");
    println!("{:?}", vec![7i32, 300, -1].into_iter().map(u8::try_from).map(|r| r.is_ok()).collect::<Vec<_>>());
    println!("{:?}", [1i64, -1].iter().map(|n| u64::try_from(*n).unwrap_or(0)).collect::<Vec<_>>());
    println!("{:?}", vec![1i64, -1].into_iter().map(u64::try_from).map(|r| r.unwrap_or(0)).collect::<Vec<u64>>());
    println!("{:?}", vec![1i64, -1].into_iter().map(usize::try_from).filter_map(Result::ok).collect::<Vec<usize>>());
    println!("{:?} {:?}", Some(200u8).map(i8::try_from), Some(20u32).map(i8::try_from));
    println!("{:?}", Some(300u16).and_then(|n| u8::try_from(n).ok()));
    println!("{:?}", try_all(&[5, 300, -1], u8::try_from));
    println!("{:?}", "aé".chars().map(u8::try_from).collect::<Result<Vec<u8>, _>>());
    println!("{:?} {}", "aé日".chars().map(|c| u8::try_from(c).ok()).collect::<Vec<_>>(), "日".chars().map(u8::try_from).all(|r| r.is_err()));
    println!("{:?} {:?}", <u8 as TryFrom<char>>::try_from('é'), <char as TryFrom<u32>>::try_from(0xD800).is_ok());
    println!("{:?}", "66".parse::<u32>().ok().and_then(char::from_u32));

    println!("{:?} {:?}", Port::try_from(70000i32), Port::try_from(7000i32));
    println!("{:?} {:?}", <u8>::try_from(300i32), <u8 as TryFrom<i32>>::try_from(-1));
    let r: Result<u8, _> = TryFrom::try_from(300i32);
    println!("{r:?} {} {}", Byte::wrapping_add(200, 100), Byte::MAX);
    println!("{:?} {:?}", Port::from_str("70000").is_ok(), Port::from_str_radix("ffff", 16));
    println!("{:?} {:?}", <u8>::from_str("300").is_ok(), <u8 as FromStr>::from_str("30"));
    println!("{:?} {:?}", f32::from_str("0.1"), bool::from_str("true"));

    let a: u8 = str::parse("300").unwrap_or(7);
    let b: u8 = TryInto::try_into(300i32).unwrap_or(7);
    let c: i8 = str::parse::<i8>("200").unwrap_or(8);
    let d: Vec<u8> = ["1", "300"].iter().map(|t| str::parse(t).unwrap_or(9)).collect();
    println!("{a} {b} {c} {d:?}");
    println!("{:?}", ["1", "300"].into_iter().map(str::parse::<u8>).map(|r| r.unwrap_or(4)).collect::<Vec<_>>());
    println!("{:?}", all(&["1", "300", "x"], |t| t.parse::<u8>().ok()));
    println!("{:?}", ["4", "x"].into_iter().map(i64::from_str).filter_map(Result::ok).collect::<Vec<_>>());

    let v: [u8; 4] = ["10", "300", "-1", "x"].map(|p| p.parse().unwrap_or(0));
    let w: [i8; 3] = [1i32, 200, -5].map(|n| n.try_into().unwrap_or(0));
    println!("{v:?} {w:?}");
    println!("{} {}", None::<u8>.unwrap_or("300".parse().unwrap_or(3)), None::<i8>.map_or("200".parse().unwrap_or(4), |n| n));
    println!("{:?} {}", None::<u8>.or("300".parse().ok()), None::<u8>.unwrap_or_else(|| "300".parse().unwrap_or(5)));

    println!("{}", AtomicU8::new("300".parse().unwrap_or(7)).load(Ordering::SeqCst));
    println!("{}", AtomicU32::new("-1".parse().unwrap_or(7)).load(Ordering::SeqCst));
    println!("{}", AtomicI32::new("3000000000".parse().unwrap_or(-7)).load(Ordering::SeqCst));
    let count = AtomicUsize::new("-1".parse().unwrap_or(7));
    count.fetch_add("-1".parse().unwrap_or(2), Ordering::SeqCst);
    println!("{}", count.into_inner());

    let n = "3000000000".parse().unwrap_or(5);
    let x: i64 = n.into();
    println!("{x} {n}");
    let byte: u8 = 200;
    let letter: char = byte.into();
    println!("{letter} {}", i64::from("3000000000".parse().unwrap_or(6)));
}
