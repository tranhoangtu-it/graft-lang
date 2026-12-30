// `cycle` calls the functions of a chain again, `rev` turns `zip` and `step_by` round, `len` calls
// nothing, and a `zip` with a list that is taken apart asks its first side once more.
fn show(x: i32) -> i32 {
    println!("show {x}");
    x
}

fn double(n: i32) -> i32 {
    n * 2
}

struct Shape {
    w: i32,
    h: i32,
}

impl Shape {
    fn area(&self) -> i32 {
        self.w * self.h
    }
}

fn main() {
    let v = vec![5, 3, 8, 1, 9];
    let w = vec!["a", "b", "c"];
    println!("{:?}", v.iter().map(|x| show(*x)).cycle().take(7).collect::<Vec<_>>());
    println!("{:?}", v.iter().filter(|x| show(**x) > 4).cycle().skip(2).step_by(3).take(3).collect::<Vec<_>>());
    println!("{:?}", v.iter().filter(|x| show(**x) > 40).cycle().next());
    for (x, name) in v.iter().take(2).map(|x| 40 / x).cycle().zip(&w) {
        println!("{x} {name}");
    }
    let none: Vec<i32> = Vec::new();
    println!("{:?}", none.iter().map(|x| show(*x)).cycle().next());

    println!("{:?}", v.iter().map(|x| show(*x)).step_by(2).rev().collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| show(*x)).step_by(3).rev().find(|x| *x < 9));
    println!("{:?}", v[..4].iter().map(|x| show(*x)).step_by(2).rev().next());
    println!("{:?}", v.iter().map(|x| show(*x)).zip(w.iter()).rev().next());
    println!("{:?}", w.iter().zip(v.iter().map(|x| show(*x))).rev().collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| show(*x)).zip(v.iter().skip(1).map(|x| show(x * 10))).rev().nth(1));
    let shapes = [Shape { w: 1, h: 2 }, Shape { w: 3, h: 4 }, Shape { w: 5, h: 6 }];
    for (area, name) in shapes.iter().map(|s| s.area()).zip(w.iter()).rev() {
        println!("{name} {area}");
    }

    println!("{}", v.iter().map(|x| show(*x)).skip(1).len());
    println!("{}", v.iter().map(|x| show(*x)).take(2).len());
    println!("{}", v.iter().map(|x| show(*x)).skip(1).step_by(3).zip(w.iter()).len());
    println!("{}", v.iter().map(|x| show(*x)).skip(1).count());

    for (x, n) in v.iter().map(|x| show(*x)).zip([1, 2]) {
        println!("{x} {n}");
    }
    for (x, n) in v.iter().map(|x| show(*x)).zip([1, 2].iter()) {
        println!("{x} {n}");
    }
    println!("{:?}", v.iter().map(|x| show(*x)).zip(vec![7, 8]).find(|(_, n)| *n == 9));
    println!("{:?}", v.iter().map(|x| show(*x)).zip(w.clone()).nth(1));
    println!("{:?}", v.iter().map(|x| show(*x)).zip(vec![7, 8]).collect::<Vec<_>>());
    for (a, b) in v.iter().map(|x| double(*x)).zip(["one", "two", "three"]) {
        println!("{a} {b}");
    }
    for (n, name) in v.iter().flat_map(|x| vec![*x, double(*x)]).zip(w.iter()) {
        println!("{n} {name}");
    }
    let mut far = v.iter().map(|x| show(*x)).cycle();
    println!("{:?} {:?}", far.next(), far.nth(5));

    let many: Vec<i64> = (1..100_001).collect();
    println!("{:?}", many.iter().skip(99_990).map(|x| 1_000_000 / x).take(2).collect::<Vec<_>>());
    println!("{:?}", many.iter().enumerate().skip(99_998).map(|(i, x)| 1_000_000 / x + i as i64).collect::<Vec<_>>());
    println!("{:?}", many.iter().step_by(40_000).map(|x| 1_000_000 / x).collect::<Vec<_>>());
    println!("{:?}", many.iter().rev().skip(usize::MAX).map(|x| 1 / x).next());
    println!("{:?}", (1..50).skip(45).map(|x| 100 / x).collect::<Vec<_>>());
    println!("{:?}", (1..).skip(45).map(|x| 100 / x).take(2).collect::<Vec<_>>());
    println!("{:?}", many.iter().zip(&v).skip(3).map(|(a, b)| 10 / a + *b as i64).collect::<Vec<_>>());
    println!("{:?}", many.iter().take(5).skip(3).map(|a| 10 / a).collect::<Vec<_>>());
    let two = [6, 0];
    println!("{:?}", two.iter().map(|x| show(*x)).take(4).enumerate().rposition(|(i, x)| i == 0 && x > 5));
    println!("{:?}", two.iter().map(|x| show(*x)).skip(3).enumerate().rposition(|(_, x)| x > 5));
    println!("{:?}", two.iter().map(|x| show(*x)).zip(w.iter()).enumerate().rev().next());
}
