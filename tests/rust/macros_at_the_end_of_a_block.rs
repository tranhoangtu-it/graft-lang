macro_rules! val { ($x:expr) => { $x + 1 }; }
macro_rules! two { ($x:expr) => { println!("a{}", $x); println!("b{}", $x); }; }
macro_rules! noop { ($($t:tt)*) => {}; }
macro_rules! ret { ($x:expr) => { return $x; }; }
macro_rules! print_it { ($x:expr) => { println!("{}", $x) }; }
macro_rules! ifm { ($c:expr) => { if $c { println!("yes") } else { println!("no") } }; }
macro_rules! mat { ($c:expr) => { match $c { 1 => println!("one"), _ => println!("other") } }; }
macro_rules! forr { ($n:expr) => { for i in 0..$n { print!("{} ", i); } println!(); }; }
macro_rules! blk { ($n:expr) => { { println!("blk {}", $n); } }; }
fn a(x: i32) -> i32 { val!(x) }
fn b(x: i32) -> i32 { if x > 3 { val!(x) } else { val! { x * 2 } } }
fn c(x: i32) -> i32 { if x > 0 { ret!(x); } ret! { -x } }
fn d() { print_it!("d") }
fn e() { two!(1); }
fn main() {
    println!("{} {} {} {}", a(1), b(4), b(1), c(-5));
    d(); e();
    noop!(anything goes { here });
    noop! { x }
    ifm!(true); ifm!(1 > 2);
    mat!(1); mat! { 2 }
    forr!(3);
    blk!(1); blk! { 2 }
    let v = { let k = 3; val!(k) }; println!("{v}");
    let w = match v { 4 => val!(10), n => val!(n) }; println!("{w}");
    let z = [val!(1), val!(2) * 2]; println!("{:?}", z);
    if val!(1) == 2 && val!(2) > 2 { println!("cond"); }
    while val!(0) > 1 { }
    let c = |q: i32| val!(q) * 2; println!("{}", c(4));
    two! { "z" }
}
