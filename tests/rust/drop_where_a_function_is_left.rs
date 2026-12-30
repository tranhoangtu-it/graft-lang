// Compare with rustc: when a value with a function `drop` goes away.
#![allow(unused)]
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn make(s: &'static str) -> Result<Noisy, String> {
    if s == "bad" { Err("bad".to_string()) } else { Ok(Noisy(s)) }
}
fn all() -> Result<Vec<Noisy>, String> {
    Ok(vec![make("1")?, make("2")?, make("bad")?])
}
struct P {
    a: Noisy,
    b: Noisy,
}
fn pair() -> Result<P, String> {
    Ok(P { a: make("a")?, b: make("bad")? })
}
fn partial_vec() {
    println!("{}", all().is_err());
    println!("{}", pair().is_err());
}

fn show(n: &Noisy) -> usize {
    println!("show {}", n.0);
    1
}
fn run() -> usize {
    let _a = Noisy("a");
    return show(&Noisy("t"));
}
fn last_return() {
    println!("{}", run());
}

fn looked_up() -> Option<Noisy> {
    Some(Noisy("tmp"))
}
fn match_with_semicolon() {
    let _a = Noisy("a");
    match looked_up() {
        Some(_) => println!("some"),
        None => println!("none"),
    };
}

fn late_init() {
    for k in 0..2 {
        let x;
        let y = Noisy("y");
        if k == 0 {
            x = Noisy("x0");
        } else {
            x = Noisy("x1");
        }
        println!("{} {}", x.0, y.0);
    }
    let mut z = Noisy("z");
    for k in 0..3 {
        if k == 1 {
            drop(z);
            z = Noisy("z again");
        }
        println!("k {}", k);
    }
    println!("{}", z.0);
}

fn ignore<T>(t: T) {
    let _ = t;
    println!("ignored");
}
fn first<T, U>((a, _): (T, U)) -> T {
    println!("first");
    a
}
fn hold<T>(t: T) -> Vec<T> {
    let mut v = Vec::new();
    v.push(t);
    v
}
fn generic_ignore() {
    ignore(Noisy("g"));
    let f = first((Noisy("x"), Noisy("y")));
    println!("{}", f.0);
    let h = hold(Noisy("h"));
    println!("{}", h.len());
}

fn labeled() {
    let _top = Noisy("top");
    'outer: for i in 0..3 {
        let _o = Noisy("o");
        for j in 0..3 {
            let _i = Noisy("i");
            if j == 1 {
                println!("continue outer {}", i);
                continue 'outer;
            }
            if i == 1 {
                println!("break outer");
                break 'outer;
            }
        }
    }
    let r = loop {
        let v = Noisy("v");
        break v;
    };
    println!("r {}", r.0);
}

fn main() {
    println!("-- partial vec");
    partial_vec();
    println!("-- last return");
    last_return();
    println!("-- match with semicolon");
    match_with_semicolon();
    println!("-- late init");
    late_init();
    println!("-- generic ignore");
    generic_ignore();
    println!("-- labeled");
    labeled();
}
