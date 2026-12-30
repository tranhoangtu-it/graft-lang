macro_rules! opt { ($a:expr; $b:expr) => { $a + $b }; ($a:expr) => { $a }; }
macro_rules! kv { ($($k:ident : $v:expr),* $(; $rest:ident)?) => {{ let mut s = String::new(); $(s += &format!("{}={};", stringify!($k), $v);)* $(s += stringify!($rest);)? s }}; }
macro_rules! f { ($a:ident + $b:ident) => { "plus" }; ($a:ident - $b:ident) => { "minus" }; ($a:ident . $b:ident) => { "dot" }; ($a:ident :: $b:ident) => { "path" }; ($a:ident -> $b:ident) => { "arrow" }; ($a:ident $b:ident) => { "two" }; ($a:ident) => { "one" }; ($($t:tt)+) => { "many" }; () => { "none" }; }
macro_rules! br { ([$($a:tt)*]) => { "square" }; (($($a:tt)*)) => { "round" }; ({$($a:tt)*}) => { "curly" }; }
macro_rules! num { ($a:literal .. $b:literal) => { $b - $a }; ($a:literal) => { $a }; }
macro_rules! bang { ($a:ident !) => { stringify!($a!) }; ($a:ident ? $b:ident) => { stringify!($a ? $b) }; }
fn main() {
    println!("{} {}", opt!(1; 2), opt!(3)); println!("{} {}", kv!(a: 1, b: "x"; end), kv!());
    println!("{} {} {} {} {} {} {} {} {}", f!(a + b), f!(a - b), f!(a . b), f!(a::b), f!(a -> b), f!(a b), f!(a), f!(a b c), f!());
    println!("{} {} {}", br!([1, 2]), br!((a)), br!({})); println!("{} {}", num!(3 .. 9), num!(4)); println!("{} {}", bang!(x!), bang!(x ? y));
}
