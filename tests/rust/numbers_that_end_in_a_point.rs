fn half(x: f64) -> f64 { x / 2. }
fn main() {
    let v = vec![1., 2., 3.5];
    let a: [f64; 2] = [1., 2.];
    println!("{:?} {:?} {} {}", v, a, half(3.), 1. + 2.);
    let x = 5.; let y = if x > 3. { 1. } else { 0. }; println!("{y}");
    for i in 0..2 { println!("{}", i as f64 * 1.); }
    let t = (1, 2.); println!("{} {}", t.0, t.1);
    let z = 1.
        + 2.; println!("{z}");
    println!("{}", 1.5e3 + 1.0E-2 + 2.);
    match 3 { 1..=2 => println!("a"), _ => println!("c") }
}
