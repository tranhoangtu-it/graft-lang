macro_rules! twice { ($e:expr) => { $e * 2 }; }
fn late() -> i32 { twice!(4) }
macro_rules! make_fn { ($name:ident, $ret:ty, $body:expr) => { fn $name() -> $ret { $body } }; }
make_fn!(seven, i32, 7);
make_fn! { hello, String, "hello".to_string() }
make_fn![pi, f64, 3.14];
macro_rules! make_struct {
    ($name:ident { $($field:ident : $t:ty),* $(,)? }) => {
        #[derive(Debug, Clone, PartialEq)]
        struct $name { $($field: $t),* }
        impl $name {
            fn new($($field: $t),*) -> Self { $name { $($field),* } }
            fn fields() -> Vec<&'static str> { vec![$(stringify!($field)),*] }
        }
    };
}
make_struct!(Point { x: i32, y: i32 });
make_struct! { User { name: String, age: u8, } }
macro_rules! consts { ($($n:ident = $v:expr;)*) => { $(const $n: i64 = $v;)* }; }
consts! { ONE = 1; TWO = ONE + 1; TEN = 10; }
fn main() {
    println!("{} {} {} {}", late(), seven(), hello(), pi());
    let p = Point::new(1, 2);
    println!("{:?} {:?}", p, Point::fields());
    let u = User::new("Ann".to_string(), 3);
    println!("{:?} {:?} {}", u, User::fields(), u.name);
    println!("{}", ONE + TWO * TEN);
    macro_rules! inner { ($($x:expr),*) => { [$($x * 10),*] } }
    println!("{:?}", inner!(1, 2 + 3));
    macro_rules! ty { () => { u8 } }
    let b: ty!() = 200;
    println!("{}", b);
    macro_rules! st { ($x:ident) => { let $x = 5; println!("{}", $x); } }
    st!(q);
    println!("{}", q + 1);
}
