macro_rules! check {
    ($name:expr, $got:expr, $want:expr) => {
        let got = $got; let want = $want;
        if got == want { println!("ok   {}", $name); } else { println!("FAIL {}: got {:?}, want {:?}", $name, got, want); }
    };
}
macro_rules! cases {
    ($f:ident : $($input:expr => $want:expr),+ $(,)?) => {
        let mut passed = 0; let mut failed = 0;
        $( if $f($input) == $want { passed += 1; } else { failed += 1; println!("{}({:?}) is not {:?}", stringify!($f), $input, $want); } )+
        println!("{}: {} passed, {} failed", stringify!($f), passed, failed);
    };
}
macro_rules! timed { ($label:expr, $body:expr) => {{ let start = 5u64; let result = $body; let _ = start; println!("{} done", $label); result }}; }
macro_rules! assert_approx { ($a:expr, $b:expr, $eps:expr) => { assert!(($a - $b).abs() < $eps, "{} != {}", $a, $b) }; }
macro_rules! dbg_all { ($($x:ident),*) => { $(print!("{}={:?} ", stringify!($x), $x);)* println!(); }; }
fn fib(n: u32) -> u64 { if n < 2 { n as u64 } else { fib(n - 1) + fib(n - 2) } }
fn size(s: &str) -> usize { s.len() }
fn main() {
    let got = 10; let passed = "outer";
    check!("add", 1 + 1, 2);
    check!("got", got, 11);
    cases!(fib: 0 => 0, 1 => 1, 10 => 55, 5 => 6);
    cases!(size: "abc" => 3, "" => 0,);
    println!("{got} {passed}");
    let r = timed!("fib", fib(15)); println!("{r}");
    assert_approx!(1.0f64 / 3.0, 0.3333, 0.001);
    let a = 1; let b = "two"; let c = vec![3.0];
    dbg_all!(a, b, c);
}
