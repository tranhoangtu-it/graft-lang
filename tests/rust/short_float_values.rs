fn main() {
    let mut seed: u64 = 12345;
    let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 32) as u32 };
    for i in 0..60 {
        let a = f32::from_bits(next());
        let b = f32::from_bits(next());
        println!("{} {:?} {} {} {} {}", a, a, a + b, a * b, a - b, a / b);
        if i % 4 == 0 { println!("{} {} {}", a.to_bits(), (a as f64), (a.abs().sqrt())); }
    }
    let mut s = 1.0f32;
    for i in 0..300 {
        s = s * 1.1 + 0.3;
        if i % 3 == 0 { println!("{} {:?} {:.3} {}", s, 1.0 / s, s, s as i64); }
    }
    for e in -126..128 { let p = 2f32.powi(e); println!("{:?} {}", p, p); }
    for i in 0..200 { let x = i as f32 * 0.1; println!("{} {}", x, x + 0.05); }
    for i in 0..60 { println!("{}", (next() as f32) / 7.0); println!("{}", next() as i32 as f32); }
    println!("{:?} {:?} {:?} {:?}", f32::MAX, f32::MIN, f32::MIN_POSITIVE, f32::EPSILON);
    println!("{:?} {:?} {:?}", f32::INFINITY, f32::NEG_INFINITY, f32::NAN);
    println!("{} {}", std::f32::consts::PI, std::f32::consts::E);
    println!("{}", 16777216.0f32 + 1.0);
    println!("{:?} {:?}", "0.1".parse::<f32>(), "x".parse::<f32>());
    println!("{:?}", "3.4e39".parse::<f32>());
}
