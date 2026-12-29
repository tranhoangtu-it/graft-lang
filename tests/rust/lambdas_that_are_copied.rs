fn run<F: Fn(i32) -> i32>(f: F, n: i32) -> i32 { (0..n).map(|i| f(i)).sum() }
fn main() {
    let k = 3; let name = String::from("abc");
    let f = move |x| x * k;
    println!("{} {}", run(f, 3), run(f, 4));
    let g = move |x: i32| x + name.len() as i32;
    println!("{}", run(&g, 3)); println!("{} {}", g(1), k);
    let v = vec![1, 2, 3];
    let doubled: Vec<i32> = v.iter().map(move |x| x * k).collect();
    println!("{:?} {:?} {}", v, doubled, k);
}
