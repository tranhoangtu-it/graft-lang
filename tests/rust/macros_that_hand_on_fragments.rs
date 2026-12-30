macro_rules! inner { (0) => { "zero" }; ($e:expr) => { "expr" }; }
macro_rules! outer { ($e:expr) => { inner!($e) }; }
macro_rules! outer_tt { ($e:tt) => { inner!($e) }; }
macro_rules! kind { ($i:ident) => { "ident" }; ($l:literal) => { "literal" }; ($($t:tt)*) => { "tokens" }; }
macro_rules! fwd_l { ($l:literal) => { kind!($l) }; }
macro_rules! fwd_i { ($l:ident) => { kind!($l) }; }
macro_rules! ty_name { (i32) => { "int" }; ($t:ty) => { stringify!($t) }; }
macro_rules! arr { ($t:ty, $n:expr) => { [<$t>::default(); $n] }; }
macro_rules! key { (up) => { 1 }; (down) => { -1 }; ($k:ident) => { compile_error!("no") }; }
macro_rules! sep { ($($a:ident)|+) => { [$(stringify!($a)),+] }; ($($a:ident);+ .) => { [$(stringify!($a)),+] }; }
fn main() {
    println!("{} {} {} {}", inner!(0), outer!(0), outer_tt!(0), inner!(1));
    println!("{} {} {} {} {}", kind!(a), kind!(1), kind!(a b), kind!(-3), kind!(1 + 1));
    println!("{} {}", fwd_l!(7), fwd_i!(x));
    println!("{} {} {}", ty_name!(i32), ty_name!(Vec<i32>), ty_name!(&'static str));
    println!("{:?}", arr!(u8, 3));
    println!("{}", key!(up) + key!(down) * 2);
    println!("{:?} {:?}", sep!(a | b | c), sep!(x; y .));
}
