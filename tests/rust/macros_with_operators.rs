macro_rules! ops { ($($op:tt $f:ident),*) => { fn eval(op: &str, a: i32, b: i32) -> Option<i32> { match op { $(stringify!($op) => Some($f(a, b)),)* _ => None } } }; }
fn add(a: i32, b: i32) -> i32 { a + b } fn sub(a: i32, b: i32) -> i32 { a - b } fn shl(a: i32, b: i32) -> i32 { a << b } fn ge(a: i32, b: i32) -> i32 { (a >= b) as i32 }
ops!(+ add, - sub, << shl, >= ge);
macro_rules! token { ($s:expr; $($c:pat => $t:expr),+ $(,)?) => { $s.chars().filter(|c| !c.is_whitespace()).map(|c| match c { $($c => $t.to_string()),+ }).collect::<Vec<String>>() }; }
macro_rules! nest { ($($k:ident { $($i:ident : $v:expr),* })*) => { vec![$((stringify!($k), vec![$((stringify!($i), $v)),*])),*] }; }
macro_rules! first { ($a:expr $(, $_rest:expr)* $(,)?) => { $a }; }
macro_rules! last { ($a:expr) => { $a }; ($_a:expr, $($rest:expr),+) => { last!($($rest),+) }; }
fn main() {
    for (o, a, b) in [("+", 1, 2), ("-", 5, 3), ("<<", 1, 4), (">=", 2, 2), ("?", 0, 0)] { println!("{o} {:?}", eval(o, a, b)); }
    println!("{:?}", token!("1 + (2"; '0'..='9' => "digit", '+' | '-' => "op", '(' | ')' => "paren", _ => "other"));
    println!("{:?}", nest! { a { x: 1, y: 2 } b { } c { z: 1 + 2 } });
    println!("{} {}", first!(1, 2, 3), last!(1, 2, 3 * 4));
}
