struct Counter {
    count: u32,
    max: u32,
}

impl Counter {
    fn new(max: u32) -> Counter {
        Counter { count: 0, max }
    }
}

impl Iterator for Counter {
    type Item = u32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.count < self.max {
            self.count += 1;
            Some(self.count)
        } else {
            None
        }
    }
}

struct Fibonacci {
    a: u64,
    b: u64,
}

impl Iterator for Fibonacci {
    type Item = u64;
    fn next(&mut self) -> Option<u64> {
        let r = self.a;
        self.a = self.b;
        self.b += r;
        Some(r)
    }
}

fn fib() -> Fibonacci {
    Fibonacci { a: 0, b: 1 }
}

struct Collatz(u64);

impl Iterator for Collatz {
    type Item = u64;
    fn next(&mut self) -> Option<u64> {
        if self.0 == 0 {
            return None;
        }
        let now = self.0;
        self.0 = if now == 1 {
            0
        } else if now % 2 == 0 {
            now / 2
        } else {
            3 * now + 1
        };
        Some(now)
    }
}

fn main() {
    for x in Counter::new(3) {
        print!("{} ", x);
    }
    println!();
    let sum: u32 = Counter::new(5)
        .zip(Counter::new(5).skip(1))
        .map(|(a, b)| a * b)
        .filter(|x| x % 3 == 0)
        .sum();
    println!("sum = {}", sum);
    let v: Vec<u64> = fib().take(10).collect();
    println!("{:?}", v);
    let even: u64 = fib().take_while(|&x| x < 4_000_000).filter(|x| x % 2 == 0).sum();
    println!("even = {}", even);
    println!("{:?}", fib().find(|x| *x > 1000));
    println!("{:?}", fib().skip(5).step_by(2).take(4).collect::<Vec<_>>());
    println!("{:?}", fib().position(|x| x == 144));
    let mut c = Counter::new(10);
    println!("{:?} {:?}", c.next(), c.next());
    let rest: Vec<u32> = c.by_ref().take(3).collect();
    println!("{:?} then {:?}", rest, c.next());
    println!("{}", c.count());
    println!("{:?}", Collatz(6).collect::<Vec<u64>>());
    println!("{}", Collatz(27).count());
    println!("{:?}", Collatz(27).max());
    for (i, x) in fib().enumerate() {
        if i == 5 {
            break;
        }
        println!("{} {}", i, x);
    }
    let words: Vec<String> = Counter::new(3).map(|n| "x".repeat(n as usize)).collect();
    println!("{}", words.join("-"));
    let last = Counter::new(7).last();
    println!("{:?}", last);
    println!("{}", Counter::new(4).fold(1, |a, b| a * b));
    let mut it = Counter::new(3).peekable();
    while let Some(x) = it.next() {
        match it.peek() {
            Some(y) => println!("{} before {}", x, y),
            None => println!("{} is last", x),
        }
    }
    println!("{}", Counter::new(4).any(|x| x == 3));
    println!("{:?}", Counter::new(4).chain(Counter::new(2)).collect::<Vec<_>>());
}