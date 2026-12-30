fn main() {
    let t = "7 -300 3000000000 12";
    let all = |f: fn(&str) -> String| println!("{}", f(t));
    all(|t| t.split(' ').filter_map(|x| x.parse().ok()).fold(0, u8::max).to_string());
    all(|t| t.split(' ').filter_map(|x| x.parse().ok()).fold(0, u32::max).to_string());
    all(|t| t.split(' ').filter_map(|x| x.parse().ok()).fold(0, i32::min).to_string());
    all(|t| t.split(' ').filter_map(|x| x.parse().ok()).fold(0.0, f32::max).to_string());
    println!("{:?}", t.split(' ').filter_map(|x| x.parse().ok()).map(i16::abs).collect::<Vec<_>>());
    println!("{:?}", t.split(' ').filter_map(|x| x.parse().ok()).map(i16::unsigned_abs).collect::<Vec<_>>());
    println!("{:?}", t.split(' ').filter_map(|x| x.parse().ok()).map(u64::count_ones).collect::<Vec<_>>());
    println!("{:?}", t.split(' ').map(|x| x.parse().unwrap_or(3)).map(i8::abs).collect::<Vec<_>>());
    println!("{:?}", t.split(' ').filter_map(|x| x.parse().ok()).map(f64::abs).fold(f64::MIN, f64::max));
    println!("{:?}", t.split(' ').filter_map(|x| x.parse().ok()).reduce(i64::max));
    println!("{:?} {:?}", "9".parse().ok().map(f64::sqrt), "300".parse().ok().map(u8::is_power_of_two));
    println!("{:?} {:?}", "300".parse().ok().map(u16::leading_zeros), "-3".parse().map_or(0, i8::abs));
    println!("{:?} {:?}", "-3000000000".parse().ok().map(i32::abs), "-3000000000".parse().ok().map(i64::abs));
    let pairs = ["2", "3"].iter().map(|x| x.parse().unwrap()).zip([3u32, 2]);
    println!("{:?}", pairs.map(|(a, b)| i64::pow(a, b)).collect::<Vec<_>>());
    let mut v: Vec<_> = t.split(' ').filter_map(|x| x.parse().ok()).collect(); v.sort_by(i32::cmp);
    println!("{:?}", v);
}
