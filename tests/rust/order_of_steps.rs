fn say(n: i32) -> i32 { print!("{} ", n); n }
struct P { a: i32, b: i32, c: i32 }
fn three(a: i32, b: i32, c: i32) -> i32 { a * 100 + b * 10 + c }
fn main() {
    let p = P { c: say(3), a: say(1), b: say(2) }; println!("{}", three(p.a, p.b, p.c));
    println!("{}", three(say(1), say(2), say(3)));
    let v = [say(4), say(5)]; let i = say(1) as usize; println!("{}", v[i] + say(6) * say(7));
    println!("{}", say(0) == 1 && say(9) == 9 || say(8) == 8);
    let mut x = 5; let t = (x, { x += 1; x }, { x *= 2; x }); println!("{:?}", t);
    let mut a = vec![1, 2, 3]; let n = a.len(); a[n - 1] = { a.push(9); a.len() as i32 }; println!("{:?}", a);
    let mut k = 0; let mut b = [0; 12]; b[{ k += 1; k }] = { k += 10; k as i32 }; println!("{:?} {}", b, k);
    let o = Some(3).filter(|x| say(*x) > 2).map(|x| say(x + 1)).or_else(|| Some(say(100))); println!("{:?}", o);
    println!("{} {} {} {}", 5.5 % 2.0, -7.5f64 % 0.1, 1e300 % 7.0, -3.0f32 % 1.5); println!("{:?} {:?} {}", 1.0f64 % 0.0, f64::INFINITY % 2.0, 5.0 % f64::INFINITY); let mut ang = 725.5; ang %= 360.0; println!("{} {}", ang, (-30.1f64).rem_euclid(360.0)); let r: Vec<i32> = (1..4).map(|x| say(x)).filter(|x| say(x * 10) != 20).take(2).collect(); println!("{:?}", r);
    let z: i32 = (1..3).zip(5..).map(|(a, b)| say(a) + say(b)).sum(); println!("{}", z);
    let w = match say(2) { n if say(n + 1) == 0 => 1, 2 => say(22), _ => 3 }; println!("{}", w);
}
