macro_rules! assert_near { ($l:expr, $r:expr $(,)?) => { assert_near!($l, $r, 1e-9) }; ($l:expr, $r:expr, $tol:expr $(,)?) => {{ let (left, right): (f64, f64) = ($l, $r); if (left - right).abs() <= $tol { println!("near: {} ~ {}", stringify!($l), stringify!($r)); } else { println!("far: {left} {right}"); } }}; }
macro_rules! measure { ($name:literal, $code:expr) => {{ let result = $code; println!("{:<8}{}", concat!($name, ":"), result); result }}; }
macro_rules! printv { ($($k:ident = $v:expr),+ ; $fmt:literal) => {{ $(let $k = $v;)+ println!($fmt, $($k),+); }}; }
macro_rules! bench { ($($name:ident => $e:expr),+) => {{ let mut results: Vec<(&str, i64)> = Vec::new(); $(results.push((stringify!($name), $e as i64));)+ results.sort_by(|a, b| b.1.cmp(&a.1)); results }}; }
fn main() {
    let left = 2.0; let result = 7;
    assert_near!(left * 0.1, 0.2); assert_near!(1.0 / 3.0, 0.33, 0.01,); assert_near!(left, 3.0);
    let r = measure!("one", result * 2) + measure!("two", 3); println!("{r}");
    printv!(a = 1 + 1, b = "x"; "{} and {:?}");
    println!("{:?}", bench!(low => 1.9, high => 40u8, mid => result));
}
