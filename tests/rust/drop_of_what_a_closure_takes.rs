// Compare with rustc: when a value with a function `drop` goes away.
#![allow(unused)]
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn closure_var() {
    let f = |n: Noisy| n.0;
    let s = f(Noisy("x"));
    println!("got {}", s);
    println!("end");
}

fn first(n: Noisy) -> &'static str {
    n.0
}
fn named_fn() {
    let s = first(Noisy("x"));
    println!("got {}", s);
    println!("end");
}

fn option_map() {
    let last = Some(Noisy("h2"));
    let name = last.map(|n| n.0);
    println!("popped {:?}", name);
    println!("end");
}

fn option_map_block() {
    let last = Some(Noisy("h2"));
    let name = last.map(|n| {
        println!("in map {}", n.0);
        n.0.len()
    });
    println!("popped {:?}", name);
    println!("end");
}

fn option_and_then() {
    let last = Some(Noisy("h2"));
    let name = last.and_then(|n| if n.0.len() > 1 { Some(n.0) } else { None });
    println!("popped {:?}", name);
    println!("end");
}

fn unwrap_or_else() {
    let res: Result<Noisy, Noisy> = Err(Noisy("e"));
    let val = res.unwrap_or_else(|e| {
        println!("handling {}", e.0);
        Noisy("fallback")
    });
    println!("value {}", val.0);
    let res2: Result<u8, Noisy> = Err(Noisy("e2"));
    let v2 = res2.unwrap_or_else(|e| e.0.len() as u8);
    println!("value {}", v2);
    println!("end");
}

fn map_or() {
    let a = Some(Noisy("m1"));
    let n = a.map_or(0, |n| n.0.len());
    println!("len {}", n);
    let b: Option<Noisy> = None;
    let m = b.map_or(7, |n| n.0.len());
    println!("len {}", m);
    let c = Some(Noisy("m3"));
    let k = c.map_or_else(|| 0, |n| n.0.len());
    println!("len {}", k);
    println!("end");
}

fn result_map() {
    let r: Result<Noisy, String> = Ok(Noisy("r1"));
    let l = r.map(|n| n.0.len());
    println!("len {:?}", l);
    let e: Result<u8, Noisy> = Err(Noisy("e1"));
    let m = e.map_err(|n| n.0.len());
    println!("err {:?}", m);
    let k: Result<Noisy, Noisy> = Ok(Noisy("k1"));
    let j = k.map_err(|n| n.0.len());
    println!("ok {}", j.is_ok());
    println!("end");
}

fn main() {
    println!("-- closure var");
    closure_var();
    println!("-- named fn");
    named_fn();
    println!("-- option map");
    option_map();
    println!("-- option map block");
    option_map_block();
    println!("-- option and then");
    option_and_then();
    println!("-- unwrap or else");
    unwrap_or_else();
    println!("-- map or");
    map_or();
    println!("-- result map");
    result_map();
}
