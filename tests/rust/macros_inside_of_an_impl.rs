macro_rules! account { () => { fn balance(&self) -> i64 { self.balance } fn owner(&self) -> &str { &self.owner } }; }
macro_rules! ctor { ($($f:ident : $t:ty),*) => { fn new($($f: $t),*) -> Self { Self { $($f),* } } }; }
trait Account { fn balance(&self) -> i64; fn owner(&self) -> &str; fn kind(&self) -> String { "account".to_string() } }
struct Checking { owner: String, balance: i64 }
struct Savings { owner: String, balance: i64, rate: f64 }
impl Account for Checking { account!(); }
impl Account for Savings { account! {} fn kind(&self) -> String { format!("savings {}", self.rate) } }
impl Checking { ctor!(owner: String, balance: i64); fn add(&mut self, n: i64) { self.balance += n; } }
impl Savings { ctor! { owner: String, balance: i64, rate: f64 } }
macro_rules! op { ($name:ident, $op:tt) => { fn $name(a: i64, b: i64) -> i64 { a $op b } }; }
op!(add, +); op!(mul, *); op!(rem, %);
macro_rules! apply_all { ($a:expr, $b:expr; $($f:ident),*) => { $(println!("{}({}, {}) = {}", stringify!($f), $a, $b, $f($a, $b));)* }; }
fn main() {
    let mut c = Checking::new("Ann".into(), 5); c.add(3);
    let s = Savings::new("Bob".into(), 50, 0.5);
    let all: Vec<Box<dyn Account>> = vec![Box::new(c), Box::new(s)];
    for a in all.iter() { println!("{} {} {}", a.owner(), a.balance(), a.kind()); }
    apply_all!(7, 2; add, mul, rem);
}
