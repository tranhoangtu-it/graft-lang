fn mean<T: Into<f64> + Copy>(v: &[T]) -> f64 { let s: f64 = v.iter().map(|&x| x.into()).sum(); s / v.len() as f64 }
fn main() { println!("{} {}", mean(&[1.5, 2.5]), mean(&[1i32, 2])); println!("{}", mean(&[1u8, 4])); }
