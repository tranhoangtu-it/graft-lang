fn kind(s: &str) -> &'static str {
    match s.parse() { Ok(0u8) => "zero", Ok(1..=9) => "digit", Ok(10 | 20u8) => "round", Ok(_) => "byte", Err(_) => "none" }
}
fn neg(s: &str) -> i32 { match s.parse() { Ok(-5i8) => 1, Ok(-128..=-1) => 2, Ok(n) => n as i32, _ => -999 } }
fn main() {
    for s in ["0", "5", "10", "20", "200", "300", "-1"] { print!("{} ", kind(s)); }
    println!();
    for s in ["-5", "-128", "-129", "127", "128"] { print!("{} ", neg(s)); }
    println!();
    if let Ok(1..=100u8) = "150".parse() { println!("in"); } else { println!("out"); }
    if let Ok(0i64) = "3000000000".parse() { println!("zero"); } else { println!("no"); }
    let n = "3000000000".parse().unwrap_or(1); match n { 5u64 => println!("five"), _ => println!("{}", n) }
    println!("{}", matches!("70000".parse(), Ok(0u32..=99999)));
    println!("{}", matches!("70000".parse(), Ok(0usize..=9)));
    match b'Q' { b'A'..=b'Z' => println!("upper"), _ => println!("other") }
    match 7u16 { 1u16 | 7u16 => println!("seven"), _ => println!("other") }
    let x = match "17".parse() { Ok(n @ 1..=20u8) => n + 1, Ok(n) => n, Err(_) => 0 }; println!("{}", x);
    let t = ("300".parse().unwrap_or(1), 2); match t { (1u8, _) => println!("one"), (a, b) => println!("{} {}", a, b) }
    match "-0".parse::<i32>() { Ok(0) => println!("nought"), _ => println!("else") }
    match "340282366920938463463374607431768211455".parse() { Ok(1u128) => println!("one"), Ok(n) => println!("{}", n), Err(_) => println!("err") }
}
