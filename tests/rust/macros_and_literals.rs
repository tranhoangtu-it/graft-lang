macro_rules! row { ($($c:expr),* => $w:expr) => { [$(format!("{:<w$}", $c, w = $w)),*].join("|") }; }
macro_rules! t { ($s:literal) => { $s }; }
macro_rules! raw { ($($t:tt)*) => { [$(stringify!($t)),*].concat() }; }
macro_rules! lines { ($($l:literal)*) => { concat!($($l, "\n"),*) }; }
fn main() {
    println!("{}", row!("a", 12, 'c' => 4));
    println!("{}", t!(r#"raw "x" {y}"#)); println!("{}", t!("z \u{e9} \\ é"));
    println!("{}", raw!(a "b" 'c' 1.5 { x }));
    print!("{}", lines!("one" "two {}" "three"));
    let u = "ü"; println!("{}", row!(u => 3));
    println!(concat!("{} ", "{:?}"), 1, "q");
}
