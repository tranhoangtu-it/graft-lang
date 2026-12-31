use std::error::Error; use std::fmt; use std::io;
#[derive(Debug, PartialEq)] enum NetError { Timeout(u32), Refused { host: String } }
impl fmt::Display for NetError { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { match self { NetError::Timeout(ms) => write!(f, "timed out after {ms} ms"), NetError::Refused { host } => write!(f, "{host} refused") } } }
impl Error for NetError {}
fn call(n: i32) -> Result<(), Box<dyn Error>> { match n { 0 => Err(Box::new(NetError::Timeout(30))), 1 => Err(NetError::Refused { host: "db".into() }.into()), 2 => Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe").into()), 3 => { "x".parse::<i32>()?; Ok(()) } _ => Err("text".into()) } }
fn main() { for n in 0..5 { let e = call(n).unwrap_err();
  if let Some(net) = e.downcast_ref::<NetError>() { println!("net: {net} {}", *net == NetError::Timeout(30)); }
  else if let Some(i) = e.downcast_ref::<io::Error>() { println!("io: {:?}", i.kind()); }
  else if e.is::<std::num::ParseIntError>() { println!("number: {e}"); }
  else { println!("unknown: {e}"); }
  match e.downcast::<NetError>() { Ok(net) => println!("got {net:?}"), Err(other) => println!("still {other}") } } }
