macro_rules! a { ($x:expr) => { b!($x, x) }; }
macro_rules! b { ($x:expr, $n:ident) => {{ let $n = 5; $n * $x }}; }
macro_rules! c { ($v:expr) => {{ let mut acc = Vec::new(); c!(@go acc, $v, 3); acc }}; (@go $a:ident, $v:expr, 0) => {}; (@go $a:ident, $v:expr, $n:tt) => { for acc in 0..$n { $a.push(acc + $v); } }; }
macro_rules! d { ($x:ident) => { let mut $x = $x + 1; $x += 1; }; }
macro_rules! e { ($($x:ident),*) => { let ($($x,)*) = ($($x * 2,)*); }; }
fn main() { let x = 3; println!("{} {x}", a!(x)); let acc = 1; println!("{:?} {acc}", c!(acc)); d!(x); println!("{x}"); let y = 4; e!(x, y); println!("{x} {y}"); }
