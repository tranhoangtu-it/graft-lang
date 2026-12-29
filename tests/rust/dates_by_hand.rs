use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Date { year: i32, month: u32, day: u32 }
#[derive(Debug, PartialEq, Eq)]
enum DateError { Format(String), Month(u32), Day { day: u32, max: u32 } }
impl fmt::Display for DateError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Format(s) => write!(f, "bad date format: {s:?}"),
            Self::Month(m) => write!(f, "month {m} out of range"),
            Self::Day { day, max } => write!(f, "day {day} not in 1..={max}"),
        }
    }
}
impl std::error::Error for DateError {}
const DAYS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
const NAMES: [&str; 7] = ["Sat", "Sun", "Mon", "Tue", "Wed", "Thu", "Fri"];
fn is_leap(y: i32) -> bool { (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 }
fn days_in(y: i32, m: u32) -> u32 { if m == 2 && is_leap(y) { 29 } else { DAYS[(m - 1) as usize] } }
impl Date {
    fn new(year: i32, month: u32, day: u32) -> Result<Self, DateError> {
        if !(1..=12).contains(&month) { return Err(DateError::Month(month)); }
        let max = days_in(year, month);
        if day == 0 || day > max { return Err(DateError::Day { day, max }); }
        Ok(Date { year, month, day })
    }
    fn next(self) -> Date {
        if self.day < days_in(self.year, self.month) { Date { day: self.day + 1, ..self } }
        else if self.month < 12 { Date { month: self.month + 1, day: 1, ..self } }
        else { Date { year: self.year + 1, month: 1, day: 1 } }
    }
    fn weekday(&self) -> &'static str {
        let (mut m, mut y) = (self.month as i32, self.year);
        if m < 3 { m += 12; y -= 1; }
        let k = y % 100; let j = y / 100;
        NAMES[((self.day as i32 + 13 * (m + 1) / 5 + k + k / 4 + j / 4 + 5 * j) % 7) as usize]
    }
}
impl std::str::FromStr for Date {
    type Err = DateError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || DateError::Format(s.to_string());
        let mut parts = s.split('-');
        let y = parts.next().ok_or_else(bad)?.parse::<i32>().map_err(|_| bad())?;
        let m = parts.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
        let d = parts.next().and_then(|p| p.parse().ok()).ok_or_else(bad)?;
        if parts.next().is_some() { return Err(bad()); }
        Date::new(y, m, d)
    }
}
impl fmt::Display for Date { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day) } }
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let d: Date = "2024-02-28".parse()?;
    let mut x = d;
    for _ in 0..3 { x = x.next(); print!("{} {}, ", x, x.weekday()); }
    println!();
    for s in ["2023-02-29", "2023-13-01", "2023-1", "abc", "1999-12-31", "2020-01-01-01"] {
        match s.parse::<Date>() { Ok(d) => println!("{} -> {}", d, d.next()), Err(e) => println!("{}", e) }
    }
    let mut all = vec![Date::new(2020, 5, 1)?, Date::new(2019, 12, 31)?, Date::new(2020, 1, 1)?];
    all.sort();
    println!("{}", all.iter().map(Date::to_string).collect::<Vec<_>>().join(" < "));
    println!("{:?}", all.iter().max());
    Ok(())
}
