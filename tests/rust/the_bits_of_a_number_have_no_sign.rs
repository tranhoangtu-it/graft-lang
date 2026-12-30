fn main() {
    println!("{} {} {}", (-1.5f64).to_bits(), 1.5f64.to_bits(), (-1.5f64).to_bits() >> 52);
    let b = (-0.25f64).to_bits(); println!("{} {}", b as i64, f64::from_bits(b));
    println!("{:x} {:#018x} {:b}", (-2.0f64).to_bits(), 1.0f64.to_bits(), 0.5f64.to_bits());
    let e = ((b >> 52) & 0x7ff) as i64 - 1023; println!("{}", e);
    println!("{}", f64::from_bits(0x8000000000000000)); println!("{}", f64::from_bits(13832806255468478464));
    let u: u64 = b; println!("{}", u > 1); println!("{}", f64::from_bits(u ^ (1 << 63)));
    println!("{} {}", (-3.5f64).signum(), (2.5f64).signum());
    println!("{}", (1e22f64).sin()); println!("{}", 1e30 as u128);
    let v: Vec<u64> = vec![1.0, -1.0].iter().map(|x: &f64| x.to_bits()).collect(); println!("{:?}", v);
    let mut h = std::collections::HashMap::new(); h.insert((-1.0f64).to_bits(), 1); println!("{:?}", h.get(&13830554455654793216));
}
