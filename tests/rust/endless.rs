use std::iter;

struct Fibonacci { a: u64, b: u64 }
impl Fibonacci { fn new() -> Self { Fibonacci { a: 0, b: 1 } } }
impl Iterator for Fibonacci {
    type Item = u64;
    fn next(&mut self) -> Option<Self::Item> {
        let r = self.a;
        self.a = self.b;
        self.b += r;
        Some(r)
    }
}

struct Countdown(u32);
impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0 + 1) } }
}

fn collatz(n: u64) -> impl Iterator<Item = u64> { iter::successors(Some(n), |&x| if x == 1 { None } else if x % 2 == 0 { Some(x / 2) } else { Some(3 * x + 1) }) }

fn main() {
    let v: Vec<u64> = Fibonacci::new().take(10).collect();
    println!("{:?}", v);
    let s: u64 = Fibonacci::new().take_while(|&x| x < 1000).filter(|x| x % 2 == 0).sum();
    println!("{}", s);
    for (i, x) in Fibonacci::new().enumerate().skip(5).step_by(2).take(3) { println!("{} {}", i, x); }
    println!("{:?}", Fibonacci::new().find(|x| *x > 50));
    println!("{:?}", Fibonacci::new().position(|x| x == 21));
    let product: u32 = Countdown(5).zip(Countdown(5).skip(1)).map(|(a, b)| a * b).filter(|x| x % 3 == 0).sum();
    println!("{}", product);
    let mut c = Countdown(3);
    while let Some(n) = c.next() { print!("{} ", n); }
    println!("liftoff");
    let mut f = Fibonacci::new();
    let first: Vec<_> = f.by_ref().take(3).collect();
    println!("{:?} then {:?}", first, f.next());
    println!("{:?}", collatz(6).collect::<Vec<_>>());
    println!("{}", collatz(27).count());
    let powers: Vec<u32> = iter::successors(Some(1u32), |x| x.checked_mul(10)).collect();
    println!("{:?}", powers);
    let mut n = 0;
    let evens: Vec<i32> = iter::from_fn(|| { n += 2; if n > 10 { None } else { Some(n) } }).collect();
    println!("{:?}", evens);
    let first_big = (1..).map(|x| x * x).find(|x| x % 7 == 0 && *x > 10).unwrap();
    println!("{}", first_big);
    let sq: Vec<i32> = (1..).filter(|x| x % 3 == 0).map(|x| x * x).take(4).collect();
    println!("{:?}", sq);
    let key = "abc";
    let msg: String = "hello world".chars().zip(key.chars().cycle()).map(|(m, k)| format!("{}{}", m, k)).collect::<Vec<_>>().join("-");
    println!("{}", msg);
    let mut seed = 7u32;
    let r: Vec<u32> = iter::repeat_with(|| { seed = (seed * 31 + 17) % 101; seed }).take(4).collect();
    println!("{:?}", r);
    println!("{}", iter::repeat("ab").take(3).collect::<String>());
    println!("{:?}", Countdown(4).max());
    println!("{:?}", Countdown(4).chain(Countdown(2)).collect::<Vec<_>>());
    println!("{}", Countdown(4).fold(String::new(), |acc, x| acc + &x.to_string()));
    println!("{:?}", Countdown(6).partition::<Vec<u32>, _>(|x| x % 2 == 0));
}
