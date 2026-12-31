use std::fmt::Debug;
trait Sum { fn total(&self) -> i64; }
macro_rules! tuple_sum { ($($n:ident $i:tt),+) => { impl Sum for ($(tuple_sum!(@t $n)),+) { fn total(&self) -> i64 { 0 $(+ self.$i as i64)+ } } }; (@t $n:ident) => { i32 }; }
macro_rules! print_all { ($($x:expr),*) => { $(show(&$x);)* }; }
fn show<T: Debug>(t: &T) { println!("<{:?}>", t); }
macro_rules! min_of { ($x:expr) => ($x); ($x:expr, $($y:expr),+) => ( std::cmp::min($x, min_of!($($y),+)) ) }
macro_rules! compose { ($f:expr) => { $f }; ($f:expr, $($rest:expr),+) => { move |x: i32| compose!($($rest),+)($f(x)) }; }
macro_rules! stack { ($t:ty; $($x:expr),*) => {{ let mut s: Vec<$t> = Vec::with_capacity(4); $(s.push($x as $t);)* s }}; }
macro_rules! getter { ($s:ident, $($f:ident: $t:ty),*) => { impl $s { $(pub fn $f(&self) -> &$t { &self.$f })* } }; }
struct Conf { name: String, size: usize }
getter!(Conf, name: String, size: usize);
fn main() {
    
    print_all!(1, "a", vec![Some(2)], (1, 'c'));
    println!("{}", min_of!(5, 2 * 3, 4));
    println!("{:?}", stack!(f64; 1, 2.5, 3u8));
    let c = Conf { name: "n".to_string(), size: 4 };
    println!("{} {}", c.name(), c.size());
}
