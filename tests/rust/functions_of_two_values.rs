fn main() {
    let f = vec![1.5, 2.5];
    println!("{:?}", f.iter().cloned().fold(f64::MIN, f64::max));
    println!(
        "{:?}",
        f.iter().copied().fold(f64::INFINITY, |a, b| a.min(b))
    );
    println!("{:?}", f.iter().cloned().fold(0.0, f64::max));
    println!("{}", f.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    let v = vec![1i32, 5];
    println!("{}", v.iter().copied().fold(0, i32::max));
    println!("{}", v.iter().fold(0, |a, b| a + b));
    println!("{}", v.iter().copied().fold(0, std::cmp::max));
    println!("{:?}", v.iter().copied().reduce(i32::min));
    let mut g = f.clone();
    g.sort_by(f64::total_cmp);
    println!("{:?}", g);
    let mut w = vec![3, 1];
    w.sort_by(i32::cmp);
    println!("{:?}", w);
    println!(
        "{:?}",
        f.iter()
            .map(|x| x * 2.0)
            .map(f64::sqrt)
            .collect::<Vec<f64>>()
            .len()
    );
}
