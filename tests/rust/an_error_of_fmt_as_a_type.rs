use std::fmt;
struct P(i32);
impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
fn check(x: i32) -> Result<i32, fmt::Error> { if x < 0 { Err(fmt::Error) } else { Ok(x) } }
fn go(s: &mut String, x: i32) -> Result<(), std::fmt::Error> {
    use std::fmt::Write;
    write!(s, "{}", check(x)?)?;
    Ok(())
}
fn main() {
    println!("{}", P(3));
    println!("{:?} {:?}", check(1), check(-1).is_err());
    let mut s = String::new();
    println!("{:?} {:?} {s}", go(&mut s, 5).is_ok(), go(&mut s, -5).is_err());
    if let Err(e) = check(-1) { println!("{e}"); }
    println!("{s}");
}
