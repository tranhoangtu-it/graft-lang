use std::convert::TryFrom;
use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

#[derive(Debug, Clone, PartialEq)]
enum AppError { Io(String), Parse(ParseIntError), Range { low: i32, high: i32, got: i32 }, Other(String) }
impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Io(s) => write!(f, "io: {s}"),
            AppError::Parse(e) => write!(f, "parse: {}", e),
            AppError::Range { low, high, got } => write!(f, "{got} not in {low}..={high}"),
            AppError::Other(s) => f.write_str(s),
        }
    }
}
impl Error for AppError { fn source(&self) -> Option<&(dyn Error + 'static)> { if let AppError::Parse(e) = self { Some(e) } else { None } } }
impl From<ParseIntError> for AppError { fn from(e: ParseIntError) -> Self { AppError::Parse(e) } }
impl From<String> for AppError { fn from(s: String) -> Self { AppError::Other(s) } }
impl From<&str> for AppError { fn from(s: &str) -> Self { AppError::Other(s.to_string()) } }
impl From<(i32, i32, i32)> for AppError { fn from((low, high, got): (i32, i32, i32)) -> Self { AppError::Range { low, high, got } } }
#[derive(Debug)]
struct DbError { code: i32 }
impl fmt::Display for DbError { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "db error {}", self.code) } }
impl Error for DbError {}
impl From<DbError> for AppError { fn from(e: DbError) -> Self { AppError::Io(format!("{}", e)) } }

fn query(n: i32) -> Result<i32, DbError> { if n > 100 { Err(DbError { code: n }) } else { Ok(n * 2) } }
fn age(text: &str) -> Result<i32, AppError> {
    let n: i32 = text.trim().parse()?;
    if n < 0 { return Err("negative".into()); }
    if n == 0 { return Err(AppError::from(format!("zero in {:?}", text))); }
    if n > 150 && n < 200 { return Err((0, 150, n).into()); }
    Ok(query(n)?)
}
fn sum(texts: &[&str]) -> Result<i32, AppError> { texts.iter().map(|t| age(t)).sum() }
fn all(texts: &[&str]) -> Result<Vec<i32>, AppError> { texts.iter().map(|t| age(t)).collect() }
fn first(texts: &[&str]) -> Result<i32, Box<dyn Error>> {
    let t = texts.first().ok_or("empty list")?;
    let n = age(t)?;
    let k: usize = "7".parse()?;
    if n as usize == k { return Err(Box::new(DbError { code: 7 })); }
    if n == 20 { return Err(Box::from("twenty")); }
    Ok(n)
}
struct Even(u32);
impl TryFrom<u32> for Even { type Error = String; fn try_from(v: u32) -> Result<Self, Self::Error> { if v % 2 == 0 { Ok(Even(v)) } else { Err(format!("{v} is odd")) } } }
fn report(e: &dyn Error) -> String { let mut s = e.to_string(); let mut src = e.source(); while let Some(inner) = src { s += &format!(" <- {inner}"); src = inner.source(); } s }
fn describe<E: Error>(r: Result<i32, E>) -> String { match r { Ok(n) => format!("ok {n}"), Err(e) => format!("err {e}") } }
fn main() {
    for t in ["12", " 7 ", "x", "", "-4", "0", "175", "101", "99999999999"] {
        match age(t) { Ok(n) => println!("{t:?} -> {n}"), Err(e) => println!("{t:?} -> {} | {:?} | {}", e, e, report(&e)) }
    }
    println!("{:?} {:?}", sum(&["1", "2"]), sum(&["1", "b"]));
    println!("{:?} {:?}", all(&["1", "2"]), all(&["1", "300", "c"]));
    println!("{:?} {:?} {:?}", first(&[]), first(&["10"]), first(&["zz"]).map_err(|e| e.to_string()));
    println!("{}", describe(query(500)));
    println!("{}", describe("5".parse::<i32>()));
    let e: Result<Even, _> = Even::try_from(3); println!("{:?}", e.map(|x| x.0));
    let f: Result<Even, String> = 8u32.try_into(); println!("{:?}", f.map(|x| x.0));
    let small: Result<u8, _> = u8::try_from(300i32); println!("{:?}", small);
    let s: u8 = 200i32.try_into().unwrap(); println!("{s}");
    let wide: i64 = 5i32.into(); let fl: f64 = 5i32.into(); let st: String = "abc".into(); println!("{wide} {fl:?} {st}");
    let r = "12a".parse::<i32>().map_err(AppError::from); println!("{:?}", r);
    let r = "12a".parse::<i32>().map_err(AppError::Parse); println!("{:?} {}", r, r == Err(AppError::Parse("z".parse::<i32>().unwrap_err())));
    let n = "12".parse::<i32>().ok().and_then(|n| n.checked_add(1)).unwrap_or(-1); println!("{n}");
    if let Err(e) = "9999999999".parse::<i32>() { match e.kind() { std::num::IntErrorKind::PosOverflow => println!("too big"), other => println!("{:?}", other) } }
}
