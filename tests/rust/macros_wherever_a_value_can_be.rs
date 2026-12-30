macro_rules! three { () => { 3 }; }
macro_rules! some_small { () => { Some(0) | Some(1) }; }
macro_rules! num { ($t:ty) => { $t }; }
macro_rules! res { ($e:expr) => { $e.parse::<i32>().map_err(|e| e.to_string()) }; }
macro_rules! field { ($s:expr, $($f:tt).+) => { $s.$($f).+ }; }
macro_rules! path { ($($p:ident)::+) => { $($p)::+ }; }
struct In { t: (i32, String) } struct Out { inner: In }
const K: i32 = three!() * 2;
static S: [i32; three!()] = [1, 2, three!()];
type N = num!(i64);
fn f(s: &str) -> Result<i32, String> { let n = res!(s)?; Ok(res!("5")? + n.min(three!())) }
fn g(x: i32) -> i32 { if x > three!() { return three!(); } match three!() { 3 => x, _ => 0 } }
fn main() {
    println!("{} {:?} {}", K, S, three!() as N);
    println!("{:?} {:?}", f("2"), f("z").is_err());
    println!("{} {}", g(9), g(1));
    for o in [Some(0), Some(5), None] { match o { some_small!() => println!("small"), _ => println!("other") } }
    println!("{:?} {}", vec![three!(); three!()], (0..three!()).map(|i| i * three!()).sum::<i32>());
    let v = Vec::<num!(u8)>::new(); println!("{}", v.len());
    let o = Out { inner: In { t: (4, "s".to_string()) } };
    println!("{} {}", field!(o, inner.t.0), field!(o, inner.t.1));
    println!("{}", path!(i32::MAX)); println!("{}", path!(String::new)().len());
    assert!(three!() == 3, "never"); assert_eq!(three!(), 3);
    let mut a = [0; 4]; a[three!()] = three!(); a[0] += three!(); println!("{:?}", a);
    let s = if three!() > 2 { "yes" } else { "no" }; println!("{s}");
    println!("{}", { three!() } + 1);
}
