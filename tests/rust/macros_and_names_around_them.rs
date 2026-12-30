macro_rules! swap { ($a:expr, $b:expr) => { { let tmp = $a; $a = $b; $b = tmp; } }; }
macro_rules! bind { ($e:expr) => { let x = $e; println!("in macro {}", x); }; }
macro_rules! using_x { ($e:expr) => {{ let x = 100; $e + x }}; }
macro_rules! max2 { ($a:expr, $b:expr) => {{ let a = $a; let b = $b; if a > b { a } else { b } }}; }
macro_rules! show { ($v:expr) => {{ let v = $v; let text = format!("{v:>5}|{}", v + 1); println!("{text}"); }}; }
macro_rules! sum { ($($x:expr),*) => {{ let mut total = 0; $(total += $x;)* total }}; }
macro_rules! apply { ($f:expr, $v:expr) => {{ let v = $v; let f = $f; f(v) }}; }
macro_rules! looped { ($n:expr, $body:expr) => { for i in 0..$n { println!("{} {}", i, $body); } }; }
macro_rules! pick { ($o:expr, $d:expr) => { match $o { Some(v) => v, None => $d } }; }
struct P { x: i32, v: i32 }
macro_rules! p { ($x:expr) => {{ let x = $x; let v = x * 2; P { x, v } }}; }
fn main() {
    let mut tmp = 1; let mut b = 2;
    swap!(tmp, b);
    println!("{tmp} {b}");
    let x = 7;
    bind!(x + 1);
    println!("{x}");
    println!("{}", using_x!(x));
    let a = 3; let b = 9;
    println!("{} {}", max2!(b, a), max2!(a, max2!(b, a + 7)));
    let v = 42;
    show!(v);
    let total = 5;
    println!("{}", sum!(total, total * 2, 1));
    let f = 10;
    println!("{}", apply!(|q| q + f, v));
    let i = 77;
    looped!(2, i + 1);
    println!("{}", pick!(None, v));
    println!("{}", pick!(Some(3), v));
    let p1 = p!(x + v);
    println!("{} {}", p1.x, p1.v);
}
