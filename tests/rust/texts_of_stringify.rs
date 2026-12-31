macro_rules! s { ($($t:tt)*) => { stringify!($($t)*) }; }
macro_rules! e { ($e:expr) => { stringify!($e) }; }
macro_rules! t { ($e:ty) => { stringify!($e) }; }
macro_rules! p { ($e:pat) => { stringify!($e) }; }
fn main() {
    println!("{}", s!(fn foo(a: i32) -> Vec<u8> { a + 1 }));
    println!("{}", e!(x.iter().map(|a| a * 2).collect::<Vec<_>>()));
    println!("{}", e!(if x > 1 { "a" } else { "b" }));
    println!("{}", e!(foo(1, 2)[3]));
    println!("{}", e!(&mut x));
    println!("{}", e!(!a && b || c));
    println!("{}", e!(Point { x: 1, y: 2 }));
    println!("{}", e!("text \"q\" \n"));
    println!("{}", e!([1, 2, 3]));
    println!("{}", e!(a[..3]));
    println!("{}", t!(HashMap<String, Vec<(i32, &str)>>));
    println!("{}", p!(Some(x) | None));
    println!("{}", s!(a , b ; c :: d));
    println!("{}", s!(a=>b, c -> d));
    println!("{}", s!('a' 'b "c" 1.0 0xFF));
    println!("{}", s!(let x = 1; #[attr] struct X;));
    println!("{}", e!(1..=5));
    println!("{}", e!(-x));
    println!("{}", e!(println!("hi {}", 3)));
    println!("{}", e!(x as f64 / 2.0));
    println!("{}", e!((a, b)));
    println!("{}", e!(return 5));
}
