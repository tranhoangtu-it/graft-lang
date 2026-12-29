use std::error::Error;
#[derive(Debug)] struct Mine; impl std::fmt::Display for Mine { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "mine") } } impl Error for Mine {}
fn a() -> Result<(), Box<dyn Error>> { Err("text")? }
fn b() -> Result<(), Box<dyn Error>> { Err(Mine)? }
fn main() {
    println!("{:?}", "".parse::<i32>()); println!("{:?}", "x".parse::<u8>()); println!("{:?}", "300".parse::<u8>()); println!("{:?}", "-300".parse::<i8>()); println!("{:?}", "-3".parse::<u8>()); println!("{:?}", "-".parse::<i8>());println!("{:?}", "+".parse::<i8>());
    println!("{:?}", "".parse::<f64>()); println!("{:?}", "x".parse::<f64>()); println!("{:?}", "x".parse::<bool>()); println!("{:?}", "xy".parse::<char>()); println!("{:?}", "".parse::<char>());
    println!("{:?}", u8::try_from(300i32)); println!("{:?}", i64::from_str_radix("zz", 16));
    println!("{} | {} | {} | {} | {}", "".parse::<i32>().unwrap_err(), "x".parse::<u8>().unwrap_err(), "300".parse::<u8>().unwrap_err(), "-300".parse::<i8>().unwrap_err(), "".parse::<f64>().unwrap_err());
    println!("{} | {} | {} | {} | {}", "x".parse::<f64>().unwrap_err(), "x".parse::<bool>().unwrap_err(), "xy".parse::<char>().unwrap_err(), "".parse::<char>().unwrap_err(), u8::try_from(300i32).unwrap_err());
    println!("{:?} {} {:?} {}", a(), a().unwrap_err(), b(), b().unwrap_err());
    println!("[{:>30}] [{:?}]", "x".parse::<u8>().unwrap_err(), "x".parse::<u8>().unwrap_err());
}
