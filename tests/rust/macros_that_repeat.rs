macro_rules! matrix { ($([$($x:expr),* $(,)?]),* $(,)?) => { vec![$(vec![$($x),*]),*] }; }
macro_rules! table { ($($name:literal : $($v:expr),+ ;)+) => { vec![$(($name, vec![$($v),+])),+] }; }
macro_rules! dispatch { ($v:expr; $($($p:literal)|+ => $r:expr),+ ; _ => $d:expr) => { match $v { $($($p)|+ => $r,)+ _ => $d } }; }
macro_rules! pairs { ($($a:ident = $b:expr),*; $c:expr) => { $(let $a = $b + $c;)* }; }
macro_rules! sum_rows { ($($($x:literal)+);+) => { [$(0 $(+ $x)+),+] }; }
macro_rules! opt { ($a:expr $(, $b:expr)? $(; $($c:ident)*)?) => {{ let mut n = $a; $(n += $b;)? $($(n += $c;)*)? n }}; }
fn main() {
    println!("{:?}", matrix!([1, 2, 3], [4, 5, 6,],));
    for (n, v) in table! { "a": 1, 2; "b": 3; } { println!("{n} {v:?}"); }
    for i in 0..6 { print!("{} ", dispatch!(i; 0 | 1 => "low", 2 | 3 => "mid"; _ => "high")); }
    println!();
    pairs!(x = 1, y = 2; 10);
    println!("{x} {y}");
    println!("{:?}", sum_rows!(1 2 3; 4 5; 6));
    println!("{} {} {} {}", opt!(1), opt!(1, 2), opt!(1; x y), opt!(1, 5; x));
}
