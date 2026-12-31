#[derive(Clone, Copy, Debug, PartialEq)]
enum Level {
    Low,
    High,
}
impl From<Level> for u8 {
    fn from(l: Level) -> u8 {
        match l {
            Level::Low => 10,
            Level::High => 99,
        }
    }
}
impl TryFrom<u8> for Level {
    type Error = String;
    fn try_from(n: u8) -> Result<Self, Self::Error> {
        match n {
            10 => Ok(Level::Low),
            99 => Ok(Level::High),
            _ => Err(format!("no level {n}")),
        }
    }
}
fn main() {
    println!("{} {}", u8::from(Level::Low), u8::from(Level::High));
    let n: u8 = Level::High.into();
    println!("{} {}", n, Level::High as u8);
    println!("{:?} {:?}", Level::try_from(99), Level::try_from(5));
    let l: Result<Level, _> = 10u8.try_into();
    println!("{:?}", l);
}
