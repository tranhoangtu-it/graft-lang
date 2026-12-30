macro_rules! outer { ($x:expr) => {{ macro_rules! inner { ($y:expr) => { $y + $x } } let t = 2; inner!(t) + inner!(10) }}; }
macro_rules! gen { ($($n:ident => $v:expr),*) => { $(macro_rules! $n { () => { $v }; ($e:expr) => { $v * $e }; })* }; }
gen!(two => 2, five => 2 + 3);
macro_rules! mk { ($d:tt $name:ident) => { macro_rules! $name { ($d($d x:expr),*) => { 0 $d(+ $d x)* }; } }; }
mk!($ add_all);
fn main() { let t = 100; println!("{}", outer!(t)); println!("{} {} {}", two!(), five!(), five!(1 + 1)); println!("{}", add_all!(1, 2, 3)); }
