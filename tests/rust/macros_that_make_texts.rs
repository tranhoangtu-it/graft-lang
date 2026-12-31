macro_rules! name_of { ($x:ident) => { stringify!($x) }; ($x:expr) => { stringify!($x) }; }
macro_rules! show { ($($e:expr),+ $(,)?) => { $( println!("{} = {:?}", stringify!($e), $e); )+ }; }
macro_rules! joined { ($($s:literal),*) => { concat!($($s, "-"),*) }; }
macro_rules! log { ($lvl:ident, $($arg:tt)+) => { println!("[{}] {}", stringify!($lvl), format!($($arg)+)) }; }
macro_rules! err { ($fmt:literal $(, $arg:expr)* $(,)?) => { Err::<i32, String>(format!($fmt $(, $arg)*)) }; }
macro_rules! pr { ($fmt:expr) => { println!($fmt) }; ($fmt:expr, $($a:tt)*) => { println!($fmt, $($a)*) }; }
fn main() {
    let count = 3; let v = vec![1, 2];
    println!("{} {}", name_of!(count), name_of!(count + 1));
    show!(count, count * 2 + 1, v.len(), &v[0..1], (1, "a"));
    println!("{}", joined!("a", "b", 3, 'c', 1.5, true));
    log!(WARN, "disk {}% full, {count}", 93);
    log!(INFO, "plain");
    println!("{:?}", err!("bad {} at {}", "x", 1 + 2));
    println!("{:?}", err!("nothing"));
    pr!("just text");
    pr!("{} {:>4}", 1, 2);
    println!("{}", stringify!(a + b, c { d }));
    println!("{}", concat!("x", 1, "\ty"));
    println!("{}", line!());
    let s = "tail"; pr!("{s}");
}
