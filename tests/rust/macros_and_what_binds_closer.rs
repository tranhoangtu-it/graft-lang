macro_rules! sq { ($x:expr) => { $x * $x }; }
macro_rules! neg { ($x:expr) => { -$x }; }
macro_rules! not { ($x:expr) => { !$x }; }
macro_rules! plus { ($a:expr, $b:expr) => { $a + $b }; }
macro_rules! cast { ($x:expr, $t:ty) => { $x as $t }; }
macro_rules! call { ($x:expr, $m:ident) => { $x.$m() }; }
macro_rules! rng { ($a:expr, $b:expr) => { $a..$b }; }
macro_rules! cond { ($c:expr) => { if $c { 1 } else { 2 } }; }
macro_rules! re { ($x:expr) => { &$x }; }
macro_rules! idx { ($v:expr, $i:expr) => { $v[$i] }; }
macro_rules! clo { ($($p:ident),* => $b:expr) => { |$($p),*| $b }; }
fn main() {
    println!("{} {}", sq!(2 + 3), sq!(plus!(1, 1)));
    println!("{} {}", neg!(3 - 5), neg!(neg!(4)));
    println!("{} {}", not!(1 > 2 && true), not!(false) as i32);
    println!("{} {}", plus!(1, 2) * 10, 10 - plus!(1, 2));
    println!("{} {}", cast!(1.0 + 2.9, i32), cast!(300 - 1, u8));
    println!("{} {}", call!(-5i32, abs), call!(1 - 9i32, abs));
    let s: Vec<i32> = rng!(1 + 1, 2 * 3).collect(); println!("{:?}", s);
    println!("{}", cond!(s.len() > 2 && s[0] == 2) * 5);
    println!("{}", re!(1 + 2));
    println!("{}", idx!(s, 1 + 1) + idx!([1, 2, 3], 0));
    let add: fn(i32, i32) -> i32 = clo!(a, b => a * b + 1); println!("{}", add(3, 4));
    let t = plus!(1, 2) as f64 / 2.0; println!("{t}");
    println!("{}", plus!(if s.is_empty() { 1 } else { 2 }, 3));
    println!("{}", plus!({ let q = 3; q }, 4));
    println!("{}", -plus!(1, 2) + 4 - plus!(5, 5));
    println!("{}", plus!("a".to_string(), "b"));
}
