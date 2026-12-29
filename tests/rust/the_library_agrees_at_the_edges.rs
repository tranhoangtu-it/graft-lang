fn main() {
    let nothing: Option<i32> = None;
    let a: i32 = i32::MAX;
    println!("{:?} {:?}", a.checked_add(1), a.wrapping_add(1));
    let b: u8 = 250;
    println!(
        "{:?} {:?} {:?}",
        b.checked_add(10),
        b.wrapping_add(10),
        b.saturating_add(10)
    );
    println!(
        "{:?} {:?} {:?}",
        i64::MIN.checked_neg(),
        (-5i64).checked_abs(),
        i64::MIN.wrapping_abs()
    );
    println!(
        "{} {} {}",
        3i64.saturating_pow(50),
        (-3i64).saturating_pow(51),
        2i64.saturating_pow(10)
    );
    println!("{} {}", u64::MAX.div_ceil(2), 9usize.div_ceil(3));
    let mut s = String::from("héllo wörld");
    let t = s.split_off(6);
    println!("{s}|{t}");
    let mut r = String::from("a1b2c3é");
    r.retain(|c| !c.is_ascii_digit());
    println!("{r}");
    println!(
        "{:?} {:?} {:?}",
        Some(1).and(Some("x")),
        Some(1).xor(None),
        Some(3).and(nothing)
    );
    let nothing: Option<i32> = None;
    let mut o: Option<i32> = None;
    *o.get_or_insert(5) += 1;
    println!("{:?}", o);
    println!(
        "{:?} {:?} {:?}",
        "héé".replace("", "-"),
        "héé".matches("").count(),
        "hé".match_indices("").collect::<Vec<_>>()
    );
    println!(
        "{:?} {:?}",
        "hé".split("").collect::<Vec<_>>(),
        "".split("").collect::<Vec<_>>()
    );
    println!(
        "{} {} {} {}",
        f64::NAN.max(1.0),
        1.0f64.min(f64::NAN),
        2.0f64.max(3.0),
        2.5f32.min(1.5)
    );
    let v = [1.5, f64::NAN, 0.5];
    println!(
        "{} {}",
        v.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        v.iter().copied().fold(f64::INFINITY, f64::min)
    );
    println!(
        "{:?} {:?} {:?} {:?} {:?}",
        "Infinity".parse::<f64>(),
        "-INF".parse::<f64>(),
        "nAn".parse::<f64>().map(|x| x.is_nan()),
        "infx".parse::<f64>().is_err(),
        "e5".parse::<f64>().is_err()
    );
    println!("{} {}", 4.0f64.recip(), 0.5f32.recip());
}
