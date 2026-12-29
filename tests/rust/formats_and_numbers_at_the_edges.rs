fn main() {
    for i in 1..4 {
        println!("{:e} {:e}", i as f64, 1234.5 * i as f64);
    }
    let shown: Vec<String> = [0.00012, 5e10, -3.25]
        .iter()
        .map(|x| format!("{:e}", x))
        .collect();
    println!("{:?}", shown);
    println!(
        "{} {} {}",
        17u32.div_ceil(5),
        7usize.div_ceil(2),
        8u64.div_ceil(2)
    );
    println!(
        "{:?} {:?}",
        i64::MIN.checked_div(-1),
        i64::MIN.checked_rem(-1)
    );
    println!("{:?} {:?}", 7i64.checked_div(0), 7i64.checked_div(2));
    println!("{} {}", f64::NAN.max(1.0), 1.0f64.max(f64::NAN));
    println!("{} {}", f64::NAN.min(1.0), 1.0f64.min(f64::NAN));
    println!(
        "{:?} {:?} {:?}",
        "-nan".parse::<f64>().map(|x| x.is_nan()),
        "+infinity".parse::<f64>(),
        "nan".parse::<f64>().map(|x| x.is_nan())
    );
    println!("{:?} {}", "abc".replace("", "-"), "abc".matches("").count());
    println!("{:?}", "abc".match_indices("").collect::<Vec<_>>());
    println!(
        "{:?} {:?}",
        "abc".split("").collect::<Vec<_>>(),
        "a,b".split(',').collect::<Vec<_>>()
    );
    let mut it = "ab,cd".chars();
    let _ = it.find(|&c| c == ',');
    println!("{}", it.collect::<String>());
}
