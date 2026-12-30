use std::str::FromStr;
use std::fmt::Debug;
fn parse_or<T: FromStr>(s: &str, default: T) -> T { s.parse().unwrap_or(default) }
fn parse_where<T>(s: &str, default: T) -> T where T: FromStr, <T as FromStr>::Err: Debug { match s.parse::<T>() { Ok(x) => x, Err(e) => { println!("{e:?}"); default } } }
fn list_of<T: FromStr + Clone>(s: &str, default: T) -> Vec<T> { s.split(',').map(|p| p.parse().unwrap_or(default.clone())).collect() }
struct Reader { text: String }
impl Reader { fn next<T: FromStr>(&self, d: T) -> T { self.text.parse().ok().unwrap_or(d) } }
fn takes(x: i8) -> i8 { x }
fn main() {
    let port: u16 = parse_or("70000", 8080);
    println!("{port}");
    println!("{}", parse_or("3000000000", 1));
    println!("{}", takes(parse_or("200", -1)));
    let small: u8 = parse_where("256", 7);
    println!("{small}");
    let all: Vec<u8> = list_of("1,300,-1", 9);
    println!("{all:?}");
    let r = Reader { text: "-5".to_string() };
    let x: u32 = r.next(3);
    println!("{x}");
    let y = r.next(3);
    println!("{y}");
    let z = parse_or("99999", 5);
    println!("{}", z > 5u16);
}
