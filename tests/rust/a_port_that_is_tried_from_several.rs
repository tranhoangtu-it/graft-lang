use std::convert::{TryFrom, TryInto};
use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Port(u16);
#[derive(Debug, PartialEq)]
struct PortError(String);
impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "port: {}", self.0)
    }
}
impl std::error::Error for PortError {}
impl TryFrom<u32> for Port {
    type Error = PortError;
    fn try_from(n: u32) -> Result<Self, Self::Error> {
        u16::try_from(n)
            .map(Port)
            .map_err(|_| PortError(format!("{n} is too large")))
    }
}
impl TryFrom<i64> for Port {
    type Error = PortError;
    fn try_from(n: i64) -> Result<Self, Self::Error> {
        u32::try_from(n)
            .map_err(|_| PortError("negative".into()))
            .and_then(Port::try_from)
    }
}
impl TryFrom<&str> for Port {
    type Error = PortError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        s.parse::<u16>()
            .map(Port)
            .map_err(|e| PortError(e.to_string()))
    }
}
impl TryFrom<String> for Port {
    type Error = PortError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Port::try_from(s.as_str())
    }
}
impl From<Port> for u16 {
    fn from(p: Port) -> u16 {
        p.0
    }
}
impl From<Port> for String {
    fn from(p: Port) -> String {
        format!(":{}", p.0)
    }
}
fn open(p: Result<Port, PortError>) -> String {
    match p {
        Ok(p) => String::from(p),
        Err(e) => e.to_string(),
    }
}
fn both(a: u32, b: &str) -> Result<(Port, Port), PortError> {
    Ok((a.try_into()?, b.try_into()?))
}
fn main() {
    println!("{:?} {:?}", Port::try_from(80u32), Port::try_from(70000u32));
    println!("{:?} {:?}", Port::try_from(-1i64), Port::try_from("99"));
    println!("{:?}", Port::try_from(String::from("x")));
    println!("{:?} {:?}", both(1, "2"), both(1, "-"));
    let n: u16 = Port(5).into();
    println!("{} {}", n, u16::from(Port(6)));
    println!("{}", String::from("plain") + &String::from(Port(7)));
}
