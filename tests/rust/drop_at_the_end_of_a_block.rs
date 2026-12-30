// Compare with rustc: when a value with a function `drop` goes away.
#![allow(unused)]
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn make(s: &'static str) -> Option<Noisy> {
    Some(Noisy(s))
}
fn value() -> usize {
    let a = Noisy("a");
    match make("tmp") {
        Some(_) => a.0.len(),
        None => 0,
    }
}
fn unit() {
    let b = Noisy("b");
    match make("tmp2") {
        Some(_) => println!("some {}", b.0),
        None => println!("none"),
    }
}
fn nested(k: i32) -> usize {
    let c = Noisy("c");
    if k > 0 {
        let d = Noisy("d");
        match make("tmp3") {
            Some(_) => d.0.len() + c.0.len(),
            None => 0,
        }
    } else {
        match make("tmp4").is_some() {
            true => 7,
            false => 8,
        }
    }
}
fn params(p: Noisy) -> usize {
    let e = Noisy("e");
    match make("tmp5") {
        Some(_) => p.0.len() + e.0.len(),
        None => 0,
    }
}
fn tail_match() {
    println!("{}", value());
    unit();
    println!("{}", nested(1));
    println!("{}", nested(0));
    println!("{}", params(Noisy("p")));
    let x = {
        let y = Noisy("y");
        match make("tmp6") {
            Some(_) => y.0.len(),
            None => 0,
        }
    };
    println!("x {}", x);
    let z = Noisy("z");
    if let Some(_) = make("last") {
        println!("in the last one {}", z.0);
    }
}

fn two(a: Noisy, b: Noisy) {
    println!("two");
}
fn pats((a, _): (Noisy, Noisy), (_, d): (Noisy, Noisy)) {
    println!("pats {} {}", a.0, d.0);
}
fn mixed(a: Noisy, (b, _): (Noisy, Noisy), _: Noisy, _e: Noisy) -> usize {
    let l = Noisy("local");
    println!("mixed {} {}", a.0, b.0);
    l.0.len()
}
fn param_order() {
    two(Noisy("a"), Noisy("b"));
    println!("--");
    pats((Noisy("a"), Noisy("a_")), (Noisy("d_"), Noisy("d")));
    println!("--");
    mixed(Noisy("a"), (Noisy("b"), Noisy("b_")), Noisy("u"), Noisy("e"));
}

fn show(n: &Noisy) -> usize {
    println!("show {}", n.0);
    n.0.len()
}
fn last_expr() -> usize {
    let a = Noisy("a");
    let b = Noisy("b");
    show(&a) + show(&b)
}
fn returned() -> usize {
    let a = Noisy("ra");
    return show(&a);
}
fn temp_tail() -> usize {
    let a = Noisy("ta");
    show(&Noisy("temp")) + a.0.len()
}
fn tail_position() {
    println!("{}", last_expr());
    println!("{}", returned());
    println!("{}", temp_tail());
}

fn down(n: u32, k: Noisy) -> u32 {
    let here = Noisy("here");
    if n == 0 {
        println!("bottom {}", k.0);
        return 0;
    }
    down(n - 1, k)
}
fn tail(n: u32) -> u32 {
    let _g = Noisy("g");
    if n == 0 { 0 } else { tail(n - 1) }
}
fn recursion() {
    println!("{}", down(2, Noisy("k")));
    println!("{}", tail(2));
}

fn check(n: i32) -> Result<i32, String> {
    let a = Noisy("a");
    let r = half(n)?;
    let b = Noisy("b");
    if r > 5 {
        return Ok(r);
    }
    let c = Noisy("c");
    println!("small {} {} {}", a.0, b.0, c.0);
    Ok(r * 2)
}
fn half(n: i32) -> Result<i32, String> {
    let h = Noisy("h");
    if n % 2 == 1 {
        return Err(format!("odd {}", n));
    }
    Ok(n / 2)
}
fn early_return() {
    println!("{:?}", check(3));
    println!("{:?}", check(4));
    println!("{:?}", check(40));
}

fn main() {
    println!("-- tail match");
    tail_match();
    println!("-- param order");
    param_order();
    println!("-- tail position");
    tail_position();
    println!("-- recursion");
    recursion();
    println!("-- early return");
    early_return();
}
