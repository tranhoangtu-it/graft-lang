// What is read for a parameter of the library is of the kind that Rust has there.
use std::collections::VecDeque;

fn scale(x: f64, s: &str) -> f64 {
    let e = s.parse().unwrap_or(0);
    x * 10f64.powi(e)
}

fn power(k: i64) -> f64 {
    2f64.powi(k.try_into().unwrap_or(0))
}

fn from_match(t: &str) -> f64 {
    match t.parse() {
        Ok(e) => 2f64.powi(e),
        Err(_) => -1.0,
    }
}

fn is_valid(t: &str) -> bool {
    match t.parse() {
        Ok(t) => (-90i64..=90).contains(&t),
        Err(_) => false,
    }
}

fn main() {
    println!("{} {} {}", scale(5.0, "-3"), scale(5.0, "2"), scale(5.0, "3000000000"));
    println!("{} {} {}", power(-3), power(3), power(3_000_000_000));
    println!("{} {} {}", from_match("-1"), from_match("3"), from_match("x"));
    println!("{}", 2f64.powi("-1".parse().unwrap_or(3)));
    println!("{}", f64::powi(2.0, "-2".parse().unwrap_or(3)));
    println!("{:?}", "-2".parse().ok().map(|e| 0.5f32.powi(e)));
    println!("{}", 1.5f64.powi("-1".parse().unwrap_or_default()));

    println!("{} {}", 2i64.pow("4294967297".parse().unwrap_or(3)), 2u8.pow("-1".parse().unwrap_or(3)));
    println!("{:?} {:?}", 3u32.checked_pow("-1".parse().unwrap_or(2)), 3i8.wrapping_pow("4294967298".parse().unwrap_or(2)));
    println!("{} {}", 1u32.rotate_left("4294967299".parse().unwrap_or(4)), 1u8.wrapping_shl("-1".parse().unwrap_or(2)));
    println!("{:?}", 1i32.checked_shr("-1".parse().unwrap_or(1)));
    println!("{:?} {:?}", i64::from_str_radix("ff", "5000000000".parse().unwrap_or(16)), u8::from_str_radix("11", "-2".parse().unwrap_or(2)));
    println!("{:?} {:?}", '7'.to_digit("-1".parse().unwrap_or(8)), char::from_digit("4294967299".parse().unwrap_or(7), 10));
    println!("{:?} {:?}", char::from_u32("-1".parse().unwrap_or(66)), char::from_u32("4294967361".parse().unwrap_or(67)));
    println!("{} {}", char::from("300".parse().unwrap_or(65)), char::from(300i32.try_into().unwrap_or(66)));
    let small = "300".parse().unwrap_or(68);
    println!("{}", char::from(small));

    println!("{:?} {:?}", 5usize.checked_add_signed("-1".parse().unwrap_or(0)), 10u64.saturating_add_signed("-30".parse().unwrap_or(3)));
    println!("{} {}", 7i32.rem_euclid("300000000000".parse().unwrap_or(4)), 200u8.saturating_add("300".parse().unwrap_or(60)));
    println!("{} {}", 7u8.min("300".parse().unwrap_or(9)), (-5i32).max("3000000000".parse().unwrap_or(-7)));
    println!("{}", 50i8.clamp("-300".parse().unwrap_or(1), "300".parse().unwrap_or(9)));

    for text in ["-45", "45", "300", "3000000000", "x"] {
        let d = text.parse().unwrap_or(0);
        let state = if (-90..=90).contains(&d) { "fine" } else { "too far" };
        let day = (1u8..=31).contains(&text.parse().unwrap_or(1));
        println!("{state} {d} {day} {}", is_valid(text));
    }
    let n = "300".parse().unwrap_or(3);
    println!("{} {}", (1..5u8).contains(&n), n);
    let m: u8 = 4;
    println!("{}", (1.."300".parse().unwrap_or(3)).contains(&m));
    let hours = 0..24i8;
    println!("{}", hours.contains(&"200".parse().unwrap_or(7)));
    let open = "-3".parse().unwrap_or(1)..5;
    println!("{} {}", open.contains(&-2), open.contains(&-4));

    let mut v = vec![1, 2, 3];
    println!("{:?} {:?}", v.drain(.."-1".parse().unwrap_or(1)).collect::<Vec<_>>(), v);
    let from = "-1".parse().unwrap_or(1);
    println!("{:?} {:?}", v.drain(from..).collect::<Vec<i32>>(), v);
    let mut text = String::from("abc");
    let to = "-1".parse().unwrap_or(1);
    text.replace_range(..to, "x");
    println!("{text}");
    println!("{} {text}", text.drain(.."-2".parse().unwrap_or(1)).collect::<String>());
    let mut d: VecDeque<i32> = (1..5).collect();
    println!("{:?}", d.drain("-1".parse().unwrap_or(1)..3).collect::<Vec<_>>());
    let mut w = vec![1, 2, 3, 4];
    let cut: Vec<i32> = w.splice(.."-1".parse().unwrap_or(2), [9]).collect();
    println!("{cut:?} {w:?}");
    w.rotate_left("-1".parse().unwrap_or(1));
    println!("{w:?} {:?} {:?}", w.get("-1".parse().unwrap_or(0)), w.iter().nth("-1".parse().unwrap_or(1)));
    println!("{}", "ab".repeat("-1".parse().unwrap_or(2)));
}
