fn main() {
    let v: Vec<f64> = vec![]; let w: Vec<f32> = Vec::new(); let i: Vec<i32> = vec![];
    println!("{} {} {}", v.iter().sum::<f64>(), w.iter().sum::<f32>(), i.iter().sum::<i32>());
    println!("{:.2} {:?}", v.iter().map(|x| x * 2.0).sum::<f64>(), v.iter().filter(|x| **x > 1.0).map(|x| x + 1.0).sum::<f64>());
    println!("{} {}", v.iter().product::<f64>(), v.iter().sum::<f64>() + 0.0); println!("{} {}", [0.0].iter().sum::<f64>(), [1.5, -1.5].iter().sum::<f64>());
    let total: f64 = v.iter().sum(); println!("{}", total == 0.0); println!("{}", v.iter().fold(0.0, |a, b| a + b)); println!("{}", (0..0).map(|x| x as f64 * 0.5).sum::<f64>());
}
