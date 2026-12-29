use std::fmt;
use std::num::{ParseFloatError, ParseIntError};

#[derive(Debug)]
enum AppError {
    Parse(ParseIntError),
    Float(ParseFloatError),
    Negative(i64),
    Empty,
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            AppError::Parse(e) => write!(f, "parse error: {}", e),
            AppError::Float(e) => write!(f, "float error: {}", e),
            AppError::Negative(n) => write!(f, "negative number: {}", n),
            AppError::Empty => f.write_str("empty input"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<ParseIntError> for AppError {
    fn from(e: ParseIntError) -> Self {
        AppError::Parse(e)
    }
}

impl From<ParseFloatError> for AppError {
    fn from(e: ParseFloatError) -> Self {
        AppError::Float(e)
    }
}

fn parse_number(s: &str) -> Result<i64, AppError> {
    if s.is_empty() {
        return Err(AppError::Empty);
    }
    let n: i64 = s.trim().parse()?;
    if n < 0 {
        return Err(AppError::Negative(n));
    }
    Ok(n)
}

fn parse_ratio(s: &str) -> Result<f64, AppError> {
    let (a, b) = s.split_once('/').ok_or(AppError::Empty)?;
    let a = a.trim().parse::<f64>()?;
    let b: f64 = b.trim().parse()?;
    Ok(a / b)
}

fn sum_all(parts: &[&str]) -> Result<i64, AppError> {
    let mut total = 0;
    for p in parts {
        total += parse_number(p)?;
    }
    Ok(total)
}

fn main() {
    for s in ["42", " 7 ", "-3", "abc", "", "99999999999999999999"] {
        match parse_number(s) {
            Ok(n) => println!("{:?} -> {}", s, n),
            Err(e) => println!("{:?} -> error: {}", s, e),
        }
    }
    for s in ["1/2", "1.5 / 0.5", "x/2", "3"] {
        match parse_ratio(s) {
            Ok(n) => println!("{} -> {:.3}", s, n),
            Err(e) => println!("{} -> {}", s, e),
        }
    }
    println!("{:?}", sum_all(&["1", "2", "3"]).unwrap());
    println!("{:?}", sum_all(&["1", "x", "3"]));
    println!("{:?}", sum_all(&["1", "", "3"]));
    println!("{:?}", parse_ratio("1.2.3/4"));
}