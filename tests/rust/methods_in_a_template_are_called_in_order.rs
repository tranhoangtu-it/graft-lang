struct C { n: i32 }
impl C {
    fn go(&mut self) -> i32 { self.n += 1; println!("go {}", self.n); self.n }
    fn get(&self, k: i32) -> i32 { println!("get {k}"); k }
}
fn main() {
    let mut a = C { n: 0 };
    let mut b = C { n: 10 };
    println!("{1} {0}", a.go(), b.go());
    println!("{1} {0} {1}", a.go(), a.go());
    println!("{y} {x}", x = a.go(), y = a.go());
    println!("{1} {0}", a.get(1), a.get(2));
    let t = "t";
    println!("{y} {t} {x}", x = a.go(), y = a.go());
    println!("{1} {t} {0}", a.go(), a.go());
    println!("{:>1$}|", a.go(), a.go() as usize);
    println!("{:>w$}|{t}", a.go(), w = a.go() as usize);
    println!("{:.*}|", a.go() as usize, 1.23456789012345);
    println!("{:.1$}|", 1.5 + a.go() as f64, a.go() as usize);
}
