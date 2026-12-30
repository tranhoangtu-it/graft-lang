use std::num::ParseIntError;
use std::str::FromStr;
#[derive(Debug)]
enum Fail { Parse(ParseIntError), Range(i64) }
impl From<ParseIntError> for Fail { fn from(e: ParseIntError) -> Self { Fail::Parse(e) } }
fn port(s: &str) -> Result<u16, Fail> { let n = s.trim().parse()?; if n < 10 { return Err(Fail::Range(n as i64)); } Ok(n) }
fn age(s: &str) -> Result<u8, ParseIntError> { s.parse() }
fn age2(s: &str) -> Result<u8, String> { s.parse().map_err(|e: ParseIntError| e.to_string()) }
fn age3(s: &str) -> Result<i8, String> { let v = s.parse().map_err(|_| format!("bad {s}"))?; Ok(v) }
fn opt(s: &str) -> Option<u8> { s.parse().ok() }
fn opt2(s: &str) -> Option<u8> { let x = s.parse().ok()?; Some(x) }
fn both(s: &str) -> Result<(u8, i8), Box<dyn std::error::Error>> { let (a, b) = s.split_once(',').ok_or("no comma")?; Ok((a.parse()?, b.parse()?)) }
struct Rgb(u8, u8, u8);
impl FromStr for Rgb {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut it = s.split(',');
        let mut next = || it.next().and_then(|p| p.parse().ok()).ok_or_else(|| "bad".to_string());
        Ok(Rgb(next()?, next()?, next()?))
    }
}
fn main() {
    for s in ["300", "9", "70000", "-1", "x", "", "255", "80,300", "80,-7", "1,2,3", "1,2,300"] {
        println!("{:?} {:?} {:?} {:?} {:?} {:?}", port(s), age(s), age2(s), age3(s), opt(s), opt2(s));
        match both(s) { Ok(p) => println!("{p:?}"), Err(e) => println!("{e}") }
        match s.parse::<Rgb>() { Ok(c) => println!("{} {} {}", c.0, c.1, c.2), Err(e) => println!("{e}") }
        let small = match s.parse() { Ok(n) if n > 100u8 => 1, Ok(n) => n, Err(_) => 3 }; println!("{small}");
        let r: Result<u32, _> = s.parse::<u8>().map(|x| x.into());
        println!("{r:?}");
        let x: u16 = s.parse().unwrap_or_else(|e: ParseIntError| { println!("{e}"); 0 });
        println!("{x}");
        let y: u8 = s.parse().map_or(0, |v: u8| v / 2);
        println!("{y}");
        let z: u8 = s.parse().map(|v: u8| v / 2).unwrap_or(200);
        println!("{z}");
        if let Ok(n) = s.parse() { let m: i8 = n; println!("i8 {m}"); }
        let Ok(k) = s.parse() else { println!("none"); continue };
        let w: u8 = k;
        println!("{w}");
    }
}



