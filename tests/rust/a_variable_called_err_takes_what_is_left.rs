use std::fmt;
#[derive(Debug, Clone, PartialEq)]
enum Fault { Empty, Bad(String) }
impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self { Fault::Empty => write!(f, "empty"), Fault::Bad(s) => write!(f, "bad {}", s) }
    }
}
struct Seen { err: Result<i32, Fault>, times: usize }
fn parse(t: &str) -> Result<i32, Fault> {
    if t.is_empty() { return Err(Fault::Empty); }
    t.parse().map_err(|_| Fault::Bad(t.to_string()))
}
fn first(t: &str) -> Result<i32, Fault> {
    match parse(t) { Ok(v) => Ok(v + 1), err => err }
}
fn note(t: &str) -> Seen {
    match parse(t) { Ok(0) => Seen { err: Err(Fault::Empty), times: 0 }, err => Seen { err, times: 1 } }
}
fn show(t: Option<i32>) -> String {
    match t { Some(n) if n > 3 => format!("large {n}"), none => format!("{none:?} {:?}", none) }
}
fn both(a: Option<i32>, b: Result<i32, Fault>) -> String {
    match (a, b) { (Some(x), Ok(y)) => format!("{}", x + y), (some, err) => format!("{:?} {:?}", some, err) }
}
fn nested(t: &str) -> String {
    let ok = "outer";
    let inner = match parse(t) {
        Err(Fault::Empty) => "nothing".to_string(),
        ok => { let ok = ok.map(|v| v * 2); match ok { Ok(n) => format!("{n}"), err => format!("{}", err.unwrap_err()) } }
    };
    format!("{ok} {inner}")
}
fn main() {
    let err = parse("q");
    println!("{:?} {:?}", first("zz"), err);
    println!("{:?} {:?}", first("4"), first(""));
    for t in ["0", "7", "x"] { let s = note(t); println!("{:?} {}", s.err, s.times); }
    println!("{} {} {}", show(Some(5)), show(Some(1)), show(None));
    println!("{} {}", both(Some(1), parse("2")), both(None, parse("")));
    println!("{} {} {}", nested(""), nested("21"), nested("a"));
}
