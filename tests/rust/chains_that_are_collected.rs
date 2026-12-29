fn total(v: Vec<i32>) -> i32 { println!("in"); v.iter().sum() }
fn main() { println!("{}", total([1, 2].iter().map(|x| { println!("make {x}"); x * 2 }).collect())); let mut m = vec![0]; m.extend([1, 2].iter().map(|x| { println!("e{x}"); x + 1 })); println!("{:?}", m); }
