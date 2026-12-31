macro_rules! p { ($a:expr, $n:expr) => { $a.pow($n) }; }
macro_rules! sub { ($a:expr, $b:expr) => { $a - $b }; }
macro_rules! inc { ($p:expr) => { *$p += 1 }; }
macro_rules! push { ($v:expr, $($x:expr),+) => { { $($v.push($x);)+ $v.len() } }; }
macro_rules! cast2 { ($x:expr => $($t:ty)=>+) => { $x $(as $t)+ }; }
macro_rules! neg_abs { ($x:literal) => { $x.abs() }; }
macro_rules! andor { ($a:expr, $b:expr, $c:expr) => { $a && $b || $c }; }
macro_rules! rf { ($x:expr) => { &$x }; }
macro_rules! deref { ($x:expr) => { *$x }; }
macro_rules! rangey { ($r:expr) => { $r.len() }; }
macro_rules! clamp { ($x:expr, $lo:expr, $hi:expr) => { if $x < $lo { $lo } else if $x > $hi { $hi } else { $x } }; }
struct S { a: i32, v: Vec<i32> }
fn main() {
    println!("{} {}", p!(-2i32, 2), p!(1 + 1i32, 3));
    println!("{} {} {}", sub!(5, -3), sub!(1, sub!(2, 3)), sub!(1 << 3, 2));
    let mut n = 5; inc!(&mut n); let q = &mut n; inc!(q); println!("{n}");
    let mut s = S { a: 1, v: vec![] }; println!("{}", push!(s.v, 1, s.a + 1, 3)); println!("{:?}", s.v);
    println!("{} {}", cast2!(300i32 => u8 => i32), cast2!(-1i32 => u32 => u64));
    println!("{}", neg_abs!(-4.5f64));
    println!("{} {}", andor!(true, false || true, false), andor!(1 == 2, true, 3 > 2));
    println!("{} {}", rf!(s.v)[1], deref!(rf!(7)) + 1);
    println!("{}", rangey!(2..9));
    println!("{} {} {}", clamp!(5, 1, 3), clamp!(0 - 1, 1, 3), clamp!(2, 1, 1 + 2));
    println!("{}", clamp!(9, 1, 3) * 2);
}
