use std::fmt;
#[derive(Debug)]
enum AppError { Parse(String), Range { min: i64, max: i64, got: i64 }, Empty }
impl fmt::Display for AppError { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { match self {
    AppError::Parse(s) => write!(f, "cannot parse {s:?}"), AppError::Range { min, max, got } => write!(f, "{got} not in {min}..={max}"), AppError::Empty => write!(f, "empty") } } }
impl std::error::Error for AppError {}
macro_rules! bail { ($e:expr) => { return Err($e.into()) }; }
macro_rules! ensure { ($cond:expr, $err:expr $(,)?) => { if !($cond) { bail!($err); } }; }
macro_rules! try_parse { ($s:expr, $t:ty) => { $s.trim().parse::<$t>().map_err(|_| AppError::Parse($s.to_string())) }; }
fn parse(s: &str) -> Result<i64, AppError> {
    ensure!(!s.is_empty(), AppError::Empty);
    let n = try_parse!(s, i64)?;
    ensure!((1..=100).contains(&n), AppError::Range { min: 1, max: 100, got: n });
    Ok(n)
}
fn main() {
    for s in ["42", "", "abc", "500", " 7 "] {
        match parse(s) { Ok(n) => println!("{n}"), Err(e) => println!("error: {e}") }
    }
}
