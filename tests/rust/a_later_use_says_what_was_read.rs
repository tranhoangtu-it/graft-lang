use std::time::Duration;
fn main() {
    let args = ["prog", "3000000000", "-7", "12"];
    let n = args[1].parse().unwrap_or(10);
    let m = args[2].parse().unwrap_or(10);
    println!("{} {} {}", n, m, n * 2 + m);
    for i in 0..args[3].parse().unwrap_or(3) / 4 { print!("{i} "); }
    println!();
    let limit = args[2].parse().unwrap_or(5);
    let v: Vec<usize> = (0..10).collect();
    println!("{:?}", v.iter().take(limit).collect::<Vec<_>>());
    println!("{:?}", v.iter().skip(args[2].parse().unwrap_or(8)).collect::<Vec<_>>());
    println!("{:?}", v.chunks(args[2].parse().unwrap_or(4)).count());
    println!("{:?}", v.get(args[2].parse::<usize>().unwrap_or(4)));
    println!("{}", "x".repeat(args[2].parse().unwrap_or(4)));
    let z = vec![0u8; args[2].parse().unwrap_or(4)];
    println!("{}", z.len());
    println!("{}", 2u32.pow(args[2].parse().unwrap_or(4)));
    println!("{:?}", 250u8.checked_add(args[1].parse().unwrap_or(4)));
    println!("{:?}", 100i8.saturating_sub(args[1].parse().unwrap_or(4)));
    println!("{:?}", 7i32.max(args[1].parse().unwrap_or(4)));
    println!("{:?}", args[1].parse().unwrap_or(4).max(7u8));
    println!("{:?}", args[1].parse().unwrap_or(4).min(7i64));
    println!("{:?}", std::cmp::max(args[1].parse().unwrap_or(4), 9u16));
    println!("{}", args[1].parse().unwrap_or(4) as f64 / 2.0);
    println!("{}", args[1].parse().unwrap_or(-4) as u8);
    println!("{}", -args[1].parse().unwrap_or(4) + 1);
    println!("{:>5}|{:<5}|{:05}", args[1].parse().unwrap_or(4), args[2].parse().unwrap_or(4), args[2].parse().unwrap_or(4));
    println!("{}", args[1].parse().unwrap_or(4) == 4);
    println!("{}", if args[1].parse().unwrap_or(4) > 4 { "more" } else { "not more" });
    match args[1].parse().unwrap_or(4) { 0 => println!("zero"), 1..=9 => println!("few"), n => println!("many {n}") }
    let w = args[1].parse().unwrap_or(0) % 7;
    println!("{w}");
    let t = args[1].parse().unwrap_or(1u64) + 1;
    println!("{t}");
    let s = format!("{}", args[1].parse().unwrap_or(3)).len();
    println!("{s} {}", args[1].parse().unwrap_or(3).to_string());
    let x = Duration::from_secs(args[2].parse().unwrap_or(3));
    println!("{x:?}");
    let q = args[1].parse().unwrap_or(1);
    let r = q;
    let u: u8 = r;
    println!("{u} {q}");
    let list = [args[1].parse().unwrap_or(1), 2, 3];
    let sum: u8 = list.iter().sum();
    println!("{sum}");
    let tup = (args[1].parse().unwrap_or(1), "a");
    let b: u16 = tup.0;
    println!("{b}");
}

