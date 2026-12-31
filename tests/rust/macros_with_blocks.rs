macro_rules! unless { ($c:expr => $b:block) => { if !$c $b }; ($c:expr => $b:block else $e:block) => { if !$c $b else $e }; }
macro_rules! repeat { ($n:expr, $b:block) => { for _ in 0..$n $b }; }
macro_rules! try_or { ($e:expr, $r:expr) => { match $e { Ok(v) => v, Err(_) => return $r } }; }
macro_rules! ensure { ($c:expr, $($m:tt)*) => { if !$c { return Err(format!($($m)*)); } }; }
macro_rules! guard { ($p:pat = $e:expr; else $b:block) => { let $p = $e else $b; }; }
macro_rules! find { ($v:expr, $x:expr) => {{ let mut at = None; for (i, e) in $v.iter().enumerate() { if *e == $x { at = Some(i); break; } } at }}; }
fn num(s: &str) -> i32 { let n: i32 = try_or!(s.parse::<i32>(), -1); n * 2 }
fn half(n: i32) -> Result<i32, String> { ensure!(n % 2 == 0, "{} is odd", n); ensure!(n >= 0, "negative"); Ok(n / 2) }
fn first(o: Option<i32>) -> i32 { guard!(Some(x) = o; else { return 0; }); x }
macro_rules! gen_if { ($($c:expr => $v:expr),+ ; $d:expr) => { $(if $c { $v } else)+ { $d } }; }
fn main() {
    let mut n = 0;
    repeat!(3, { n += 1; });
    unless!(n == 2 => { println!("n is {n}"); });
    unless!(n == 3 => { println!("no"); } else { println!("three"); });
    println!("{} {}", num("21"), num("x"));
    println!("{:?} {:?} {:?}", half(4), half(3), half(-2));
    println!("{} {}", first(Some(4)), first(None));
    println!("{:?} {:?}", find!(vec![1, 5, 9], 5), find!([1, 2], 7));
    let k = 5;
    println!("{}", gen_if!(k < 3 => "small", k < 6 => "middle"; "big"));
    let r = loop { n += 1; if n > 5 { break n; } };
    println!("{r}");
}
