// What is made only to be looked at, and what stays where it is when somebody looks at it.
use std::collections::VecDeque;

struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct Number(i64);

impl Drop for Number {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct Pair {
    a: Noisy,
    b: Noisy,
}

struct Holder {
    maybe: Option<Noisy>,
    result: Result<Noisy, String>,
}

impl Holder {
    fn look(&self) {
        match self.maybe.as_ref() {
            Some(x) => println!("{}", x.0),
            None => println!("nothing"),
        }
        if let Ok(x) = self.result.as_ref() {
            println!("{}", x.0);
        }
    }
}

fn make(name: &'static str) -> Noisy {
    println!("make {}", name);
    Noisy(name)
}

fn pair() -> Pair {
    Pair {
        a: make("a"),
        b: make("b"),
    }
}

fn check(n: Number) -> Result<Number, String> {
    if n.0 < 0 {
        Err(format!("{} is too small", n.0))
    } else {
        Ok(n)
    }
}

fn parts() {
    let Pair { a, .. } = &pair();
    println!("{}", a.0);
    let r = &pair().b;
    println!("{}", r.0);
    let _ = &make("kept");
    println!("the end of parts");
}

fn main() {
    let _kept = 5;
    println!("{}", _kept);
    parts();
    println!("--");
    let mut h = Holder {
        maybe: Some(Noisy("maybe")),
        result: Ok(Noisy("result")),
    };
    h.look();
    h.look();
    h.maybe = None;
    h.look();
    println!("--");
    if make("left").0 == "left" && make("right").0 == "right" {
        println!("both");
    }
    println!("{}", make("no").0 == "x" || make("yes").0 == "yes");
    for i in 0..Number(2).0 {
        println!("{}", i);
    }
    println!("--");
    for n in (1..4).map(Number) {
        println!("use {}", n.0);
        if n.0 == 2 {
            break;
        }
    }
    println!("{}", [4, 1, 3].iter().map(|x| Number(*x)).any(|n| n.0 == 1));
    vec![7, 8].into_iter().map(|x| Number(x)).for_each(|n| println!("use {}", n.0));
    println!("--");
    let left = vec![Number(1), Number(2)];
    let right = vec![Noisy("one"), Noisy("two")];
    for (x, y) in left.into_iter().zip(right) {
        println!("{} {}", x.0, y.0);
    }
    for x in vec![Number(1)].into_iter().chain(vec![Number(2)]) {
        println!("{}", x.0);
    }
    println!("--");
    for list in [vec![Number(1), Number(-2), Number(3)], vec![Number(4), Number(5)]] {
        let all: Result<Vec<Number>, String> = list.into_iter().map(check).collect();
        match all {
            Ok(v) => println!("{} are fine", v.len()),
            Err(e) => println!("{}", e),
        }
    }
    println!("--");
    let mut q = VecDeque::new();
    q.push_back(Number(3));
    q.push_front(Number(2));
    q.push_front(Number(1));
    q.push_back(Number(4));
    println!("end");
}
