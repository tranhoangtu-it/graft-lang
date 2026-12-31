macro_rules! m { ($x:expr) => {{ let r = $x; r }}; }
macro_rules! cap { ($n:ident) => { let f = |y: i32| y + $n; println!("{}", f(1)); }; }
macro_rules! cond { ($c:expr, $a:expr) => { if $c { let v = $a; println!("v{}", v); } else { let v = $a + 1; println!("w{}", v); } }; }
macro_rules! arms { ($e:expr, $other:expr) => { match $e { (a, 0) => a + $other, (0, b) => b * $other, (a, b) => a + b + $other } }; }
macro_rules! whilelet { ($s:expr, $n:ident) => { while let Some(x) = $s.pop() { $n += x; } }; }
macro_rules! refp { ($e:expr, $y:expr) => { match $e { Some(ref n) => n.len() + $y, None => $y } }; }
macro_rules! at { ($e:expr, $y:expr) => { match $e { n @ 1..=5 => n + $y, n => n - $y } }; }
macro_rules! arr { ($e:expr, $first:expr) => { match $e { [first, .., last] => first + last + $first, _ => $first } }; }
fn main() {
    let r = 1; println!("{}", m!(m!(r + 1) + r));
    let y = 5; let f = 2; cap!(y); println!("{f}");
    let v = 8; cond!(v > 1, v); cond!(v < 1, v);
    let (a, b) = (10, 20); println!("{} {} {}", arms!((1, 0), a), arms!((0, 2), b), arms!((3, 4), a + b));
    let mut s = vec![1, 2, 3]; let mut x = 0; whilelet!(s, x); println!("{x}");
    let n = 100; println!("{} {}", refp!(Some(String::from("abc")), n), refp!(None::<String>, n));
    println!("{} {}", at!(3, n), at!(900, n));
    let first = 7; println!("{} {}", arr!(&[1, 2, 3][..], first), arr!(&[1][..], first));
}
