use std::convert::TryFrom;
use std::num::ParseIntError;
#[derive(Debug, Clone, Copy, PartialEq)]
struct Date {
    y: i32,
    m: u8,
    d: u8,
}
#[derive(Debug)]
enum DateError {
    Format,
    Number(ParseIntError),
    Range,
}
impl From<ParseIntError> for DateError {
    fn from(e: ParseIntError) -> Self {
        DateError::Number(e)
    }
}
impl TryFrom<(i32, u8, u8)> for Date {
    type Error = DateError;
    fn try_from((y, m, d): (i32, u8, u8)) -> Result<Self, DateError> {
        if (1..=12).contains(&m) && (1..=31).contains(&d) {
            Ok(Date { y, m, d })
        } else {
            Err(DateError::Range)
        }
    }
}
impl TryFrom<&str> for Date {
    type Error = DateError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        let p: Vec<&str> = s.split('-').collect();
        match p.as_slice() {
            [y, m, d] => Date::try_from((y.parse()?, m.parse()?, d.parse()?)),
            _ => Err(DateError::Format),
        }
    }
}
impl TryFrom<u32> for Date {
    type Error = DateError;
    fn try_from(n: u32) -> Result<Self, Self::Error> {
        Date::try_from(((n / 10000) as i32, (n / 100 % 100) as u8, (n % 100) as u8))
    }
}
impl std::str::FromStr for Date {
    type Err = DateError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Date::try_from(s)
    }
}
impl From<Date> for u32 {
    fn from(d: Date) -> u32 {
        d.y as u32 * 10000 + d.m as u32 * 100 + d.d as u32
    }
}
fn main() {
    for s in ["2024-02-03", "2024-13-01", "x-1-1", "1-2"] {
        println!("{:?}", Date::try_from(s));
    }
    println!(
        "{:?} {:?}",
        Date::try_from(20240203),
        Date::try_from((1999, 12, 31))
    );
    let d: Date = "2020-05-06".parse().unwrap();
    println!(
        "{} {}",
        u32::from(d),
        Date::try_from(u32::from(d)).unwrap() == d
    );
    let r: Result<Date, DateError> = (2000, 0, 1).try_into();
    println!("{}", r.is_err());
}
