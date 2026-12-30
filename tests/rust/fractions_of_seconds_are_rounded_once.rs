// Durations from fractions, to the nearest nanosecond.
use std::time::{Duration, Instant};
fn main() {
    for s in [0.9999999995, 1.5e-9, 0.1, 0.3, 1.0 / 3.0, 2.7, 1e-9, 0.5e-9, 2.5e-9, 0.000123456789, 1234.567890123, 0.9999999999, 1e9 + 0.123456789, 0.0, 4.4999e-9, 3.5e-9] {
        println!("{:?} {}", Duration::from_secs_f64(s), Duration::from_secs_f64(s).as_nanos());
    }
    let mut x = 0.0001;
    let mut sum = 0u128;
    for _ in 0..2000 { sum += Duration::from_secs_f64(x).as_nanos(); x *= 1.0073; }
    println!("{}", sum);
    let now = Instant::now();
    println!("{}", now + Duration::from_secs(400000000) > now);
    println!("{:?}", (now + Duration::from_millis(1500)) - now);
}
