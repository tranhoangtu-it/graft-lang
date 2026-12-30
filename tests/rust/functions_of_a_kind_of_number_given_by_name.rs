fn main() {
    let v = vec![200u8, 100, 7];
    println!("{}", v.iter().copied().fold(0, u8::wrapping_add)); println!("{}", v.iter().copied().fold(0, u8::saturating_add));
    println!("{:?}", v.iter().copied().try_fold(0, u8::checked_add)); println!("{:?}", v.iter().copied().reduce(u8::max));
    println!("{}", v.iter().copied().fold(0, u8::max)); println!("{}", v.iter().copied().fold(1, u8::wrapping_mul));
    println!("{}", vec![5i8, 7].into_iter().fold(-120, i8::wrapping_sub)); println!("{:?}", vec![5i64, 7].into_iter().reduce(i64::wrapping_mul));
    let mut w = vec![3, 1, 2]; w.sort_by(i32::cmp); println!("{:?}", w); w.sort_by(|a, b| b.cmp(a)); println!("{:?}", w);
    println!("{:?}", vec![1.5, 0.5].into_iter().reduce(f64::max)); println!("{}", vec![1.5, 0.5].into_iter().fold(f64::INFINITY, f64::min));
    println!("{:?}", v.iter().zip([1u8, 200, 9].iter()).map(|(a, b)| u8::abs_diff(*a, *b)).collect::<Vec<_>>());
    let f: fn(u8, u8) -> u8 = u8::wrapping_add; println!("{}", f(255, 3));
    println!("{:?}", vec![2u64, 3].into_iter().zip(vec![3u32, 4]).map(|(a, b)| u64::pow(a, b)).collect::<Vec<_>>());
}
