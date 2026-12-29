use std::str::FromStr; use std::fmt::Debug;
#[derive(Debug, PartialEq, Clone, Copy)] struct Rgb(u8, u8, u8);
#[derive(Debug, PartialEq)] enum RgbError { Count(usize), Part(String) }
impl FromStr for Rgb { type Err = RgbError; fn from_str(s: &str) -> Result<Self, Self::Err> { let p: Vec<&str> = s.split(',').collect(); if p.len() != 3 { return Err(RgbError::Count(p.len())); } let n = |i: usize| p[i].trim().parse::<u8>().map_err(|e| RgbError::Part(format!("{}: {e}", p[i]))); Ok(Rgb(n(0)?, n(1)?, n(2)?)) } }
fn read<T: FromStr>(s: &str) -> T where T::Err: Debug { s.trim().parse().unwrap() }
fn try_read<T>(s: &str) -> Option<T> where T: FromStr, <T as FromStr>::Err: Debug { s.parse().ok() }
fn both<T: FromStr>(s: &str) -> Option<(T, T)> { let (a, b) = s.split_once(' ')?; Some((a.parse().ok()?, b.parse().ok()?)) }
fn all<T: FromStr>(s: &str) -> Result<Vec<T>, String> { s.split(';').map(|x| x.parse::<T>().map_err(|_| format!("bad {x}"))).collect() }
fn strict<T: FromStr>(s: &str) -> Result<T, T::Err> { let v = s.parse::<T>()?; Ok(v) }
fn or<T: FromStr + Default>(s: &str) -> T { T::from_str(s).unwrap_or_default() }
fn why<T>(s: &str) -> String where T: FromStr + Debug, T::Err: Debug { match s.parse::<T>() { Ok(v) => format!("ok {v:?}"), Err(e) => format!("err {e:?}") } }
fn main() { let a: i32 = read(" 5 "); let b = read::<f64>("2.5"); println!("{a} {b} {:?} {:?}", try_read::<u8>("300"), try_read::<bool>("true")); println!("{:?} {:?}", both::<i64>("3 4"), both::<char>("a bc")); println!("{:?} {:?}", all::<i32>("1;2"), all::<i32>("1;x")); println!("{:?} {:?} {:?}", strict::<Rgb>("1,2,3"), strict::<Rgb>("1,2"), strict::<Rgb>("1,2,300")); println!("{:?} {:?}", strict::<i32>("q").is_err(), strict::<f32>("0.1")); println!("{} {}", or::<u16>("77"), or::<u16>("-1")); println!("{} | {} | {}", why::<i32>(""), why::<Rgb>("x"), why::<bool>("yes")); }
