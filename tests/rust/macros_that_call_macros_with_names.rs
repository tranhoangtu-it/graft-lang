macro_rules! let_it { ($n:ident, $v:expr) => { let $n = $v; }; }
macro_rules! outer { ($e:expr) => {{ let_it!(x, 5); x + $e }}; }
macro_rules! show_in { ($v:ident) => { println!("{}", $v) }; }
macro_rules! indirect { ($e:expr) => {{ let y = $e; show_in!(y); let y = y + 1; show_in!(y); y }}; }
macro_rules! nest1 { ($e:expr) => {{ let q = 1; nest2!(q + $e) }}; }
macro_rules! nest2 { ($e:expr) => {{ let q = 10; q * $e }}; }
macro_rules! lbl { ($($b:tt)*) => { 'outer: for _i in 0..3 { $($b)* } }; }
macro_rules! with { ($name:ident, $body:expr) => {{ let $name = 3; let other = 4; $body * other }}; }
macro_rules! closure { ($x:ident => $b:expr) => { |$x: i32| { let k = 2; k * $b } }; }
macro_rules! mat { ($e:expr, $d:expr) => { match $e { Some(n) if n > $d => n, Some(n) => n * $d, None => $d } }; }
macro_rules! iflet { ($e:expr, $d:expr) => { if let Some(v) = $e { v + $d } else { $d } }; }
fn main() {
    let x = 100; println!("{}", outer!(x));
    let y = 50; println!("{} {y}", indirect!(y * 2));
    let q = 1000; println!("{}", nest1!(q));
    'outer: for a in 0..3 { lbl! { if a == 1 { continue 'outer; } println!("a{a}"); break; } println!("end {a}"); }
    let other = 9; println!("{}", with!(z, z + other));
    let k = 7; let c: fn(i32) -> i32 = closure!(p => p + 7); println!("{} {k}", c(1));
    let n = 6; println!("{} {} {}", mat!(Some(9), n), mat!(Some(2), n), mat!(None, n));
    let v = 8; println!("{} {}", iflet!(Some(1), v), iflet!(None::<i32>, v));
}
