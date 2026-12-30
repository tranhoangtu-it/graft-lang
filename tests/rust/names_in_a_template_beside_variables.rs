fn f(x: i32) -> i32 { println!("f{x}"); x }
fn main() {
    let value_1 = 7;
    let n = 3;
    println!("{n} {m} {n}", n = f(n + 1), m = n);
    println!("{n} {m} {value_1}", n = value_1, m = n);
    println!("{b} {value_1} {a}", a = f(1), b = f(2));
    println!("{width} {:>width$} {:>1$}", 5, 6, width = 4);
    println!("{:>w$.p$}|{:<w$}|{:^0w$}", 1.23456, "a", 5, w = 8, p = 2);
    println!("{0:>1$} {0:<1$}| {x:?}", f(9), 5, x = Some(1));
}
