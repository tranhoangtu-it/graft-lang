// `sum` and `product` into an `Option` or a `Result` ask for no more values after the first that
// is none of them.
use std::cell::Cell;
use std::num::ParseIntError;

fn half(x: &i32) -> Option<i32> {
    println!("half of {x}");
    if x % 2 == 0 {
        Some(x / 2)
    } else {
        None
    }
}

fn number(s: &str) -> Result<i64, ParseIntError> {
    println!("reads {s}");
    s.parse()
}

struct Meter {
    calls: Cell<u32>,
}

impl Meter {
    fn root(&self, x: f64) -> Result<f64, String> {
        self.calls.set(self.calls.get() + 1);
        if x < 0.0 {
            Err(format!("no root of {x}"))
        } else {
            Ok(x.sqrt())
        }
    }
}

fn main() {
    let a: Option<i32> = [2, 3, 4].iter().map(half).sum();
    println!("{a:?}");
    let b: Option<i32> = [2, 6, 4].iter().map(|x| half(x)).product();
    println!("{b:?}");
    let c: Result<i64, _> = ["1", "2", "x", "3"].iter().map(|s| number(s)).sum();
    println!("{c:?}");
    let d: Result<i64, ParseIntError> = "4 5".split_whitespace().map(number).product();
    println!("{d:?}");
    let m = Meter { calls: Cell::new(0) };
    let e: Result<f64, String> = [4.0, 9.0, -1.0, 16.0].iter().map(|x| m.root(*x)).sum();
    println!("{e:?} {}", m.calls.get());
    let f: Result<f64, String> = [4.0, 9.0].iter().map(|x| m.root(*x)).product();
    println!("{f:?} {}", m.calls.get());
    let mut seen = Vec::new();
    let g: Option<u32> = "12a4".chars().map(|c| { seen.push(c); c.to_digit(10) }).sum();
    println!("{g:?} {seen:?}");
}
