macro_rules! cmp { ($a:expr, $($op:tt $b:expr),+) => { $($a $op $b)&&+ }; }
macro_rules! chain { ($v:expr => $($m:ident($($a:expr),*)).+) => { $v$(.$m($($a),*))+ }; }
macro_rules! index { ($v:expr; $($i:expr),+) => { $v$([$i])+ }; }
macro_rules! seti { ($v:expr; $i:expr => $x:expr) => { $v[$i] = $x; }; }
macro_rules! nested_if { ($a:expr, $b:expr) => { if $a { if $b { "both" } else { "a" } } else if $b { "b" } else { "none" } }; }
macro_rules! lam { ($($a:ident),* ; $e:expr) => { move |$($a: i64),*| -> i64 { $e } }; }
macro_rules! tup { ($($e:expr),+) => { ($($e,)+) }; }
fn main() {
    println!("{} {}", cmp!(3 + 1, > 2, < 10, != 5), cmp!(1, == 2));
    println!("{}", chain!("  a,b ".trim() => replace(",", "-") . to_uppercase() . repeat(1 + 1)));
    let mut g = vec![vec![1, 2], vec![3, 4]]; println!("{}", index!(g; 1, 0)); seti!(g[0]; 1 => 9); println!("{:?}", g);
    println!("{} {} {}", nested_if!(true, 1 > 0), nested_if!(false, true), nested_if!(false, false || false));
    let k = 3; let h = lam!(a, b; a * b + k); println!("{}", h(2, 5));
    let t = tup!(1, "x", 2.5); println!("{} {} {}", t.0, t.1, t.2);
}
