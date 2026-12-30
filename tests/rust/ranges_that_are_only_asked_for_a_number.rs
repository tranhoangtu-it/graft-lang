fn inside<T: PartialOrd>(x: T, lo: T, hi: T) -> bool { (lo..hi).contains(&x) }
fn half(x: f64) -> f64 { println!("half"); x / 2.0 }
fn main() {
    let (lo, hi) = (0.5, 1.5);
    let t = 1.5;
    println!("{} {}", (lo..hi).contains(&t), (lo..=hi).contains(&t));
    println!("{} {}", (-90.0..=90.0).contains(&-90.0), (0.0..1.0).contains(&half(1.0)));
    println!("{} {} {}", inside(3, 1, 5), inside(2.5, 0.0, 2.5), inside("b", "a", "c"));
    println!("{} {}", !(1024..).contains(&80), (..=5).contains(&5) && (..5).contains(&4));
    let port: u16 = "80".parse().unwrap_or(1); let x: f64 = "0.3".parse().unwrap_or(2.0);
    println!("{} {}", (1024..).contains(&port), (0.0..=1.0).contains(&x));
    println!("{}", (1u128..10_000_000_000_000).contains(&5_000_000_000_000));
    println!("{}", (0..10).contains(&(half(8.0).round() as i32)));
    println!("{}", (1u64..).contains(&u64::MAX));
    println!("{}", (0.0..f64::INFINITY).contains(&f64::NAN));
    println!("{}", ("a".to_string().."c".to_string()).contains(&"bb".to_string()));
    let v = [1.0, 2.0]; println!("{}", v.iter().filter(|x| (1.5..3.0).contains(*x)).count());
    println!("{}", v.iter().all(|x| (0.0..=2.0).contains(x)));
    let r = 1..4; println!("{} {}", r.contains(&3), (1..4).contains(&4));
    println!("{}", ('a'..='f').contains(&'c'));
    println!("{}", (i32::MIN..0).contains(&-5));
    if (200..300).contains(&204) && !(500..).contains(&204) { println!("ok"); }
    println!("{}", matches!(204, 200..=299) == (200..300).contains(&204));
    println!("{}", (3..).contains(&(half(8.0).floor() as i32)) );
}
