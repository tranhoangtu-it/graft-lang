use std::cmp::max;
fn min(a: i32, b: i32) -> i32 {
    println!("own");
    if a < b {
        a
    } else {
        b
    }
}
type Result<T> = std::result::Result<T, String>;
fn half(n: i32) -> Result<i32> {
    if n % 2 == 0 {
        Ok(n / 2)
    } else {
        Err(format!("odd {n}"))
    }
}
mod a {
    use std::cmp::min;
    pub fn low(x: i32, y: i32) -> i32 {
        min(x, y)
    }
    pub fn parse(s: &str) -> Result<i32, std::num::ParseIntError> {
        s.parse::<i32>()
    }
    pub struct Error(pub i32);
    impl Error {
        pub fn code(&self) -> i32 {
            self.0
        }
    }
    pub fn fail() -> Result<(), Error> {
        Err(Error(7))
    }
}
fn main() {
    println!("{} {} {}", max(1, 2), min(3, 4), a::low(5, 6));
    println!("{:?} {:?}", half(3), half(4));
    println!("{:?}", a::parse("12"));
    if let Err(e) = a::fail() {
        println!("{}", e.code());
    }
}
