struct Pt { x: i32, y: i32 }
macro_rules! mk { ($a:expr, $b:expr) => {{ let x = $a; let y = $b; Pt { x, y } }}; }
macro_rules! norm { ($p:expr) => {{ let Pt { x, y } = $p; x * x + y * y }}; }
macro_rules! fmtm { ($a:expr) => {{ let name = $a; let width = 6; format!("{name:>width$}|{name}|{0:>1$}|{n}", name, width, n = name) }}; }
macro_rules! tuple { ($a:expr) => {{ let (a, b) = ($a, $a + 1); let arr = [a, b]; arr[0] * arr[1] }}; }
macro_rules! two_lets { ($a:expr) => { let a = $a; let b = a + 1; println!("{a} {b}"); }; }
macro_rules! each { ($v:expr, $i:ident => $b:block) => { for (index, $i) in $v.iter().enumerate() { print!("{index}:"); $b } }; }
macro_rules! rec { ($n:ident; $h:expr) => { $n += $h; }; ($n:ident; $h:expr, $($t:expr),+) => { let step = $h; $n += step; rec!($n; $($t),+); }; }
fn main() {
    let (x, y) = (3, 4);
    let p = mk!(y, x); println!("{} {}", p.x, p.y);
    println!("{}", norm!(mk!(x + 1, y + 1)));
    let name = "zz"; let width = 2; println!("{} {}", fmtm!(name), width);
    let a = 5; let b = 6; println!("{}", tuple!(a + b));
    two_lets!(a * b); println!("{a} {b}"); two_lets!(b);
    let index = 90; each!(vec![1, 2], it => { println!("{} {}", it, index); });
    let step = 1000; let mut n = 0; rec!(n; 1, step, 3); println!("{n} {step}");
}
