macro_rules! v { () => { 1 }; }
fn a() -> i32 { v!() }
macro_rules! v { () => { 2 }; }
fn b() -> i32 { v!() }
macro_rules! t { ($x:expr) => { $x * 100 }; }
fn c() -> i32 { macro_rules! w { ($x:expr) => { $x + 1 }; } w!(5) }
#[macro_export]
macro_rules! exported { ($x:expr) => { $crate::helper($x) }; }
fn helper(x: i32) -> i32 { x - 1 }
fn main() {
    println!("{} {} {} {} {}", a(), b(), c(), t!(3), exported!(10));
    { macro_rules! v { () => { 3 }; } println!("{}", v!()); }
    println!("{}", v!());
    println!("{}", crate::exported!(7));
    macro_rules! make { ($n:ident, $v:expr) => { macro_rules! $n { () => { $v }; } }; }
    make!(four, 4);
    println!("{}", four!());
}
