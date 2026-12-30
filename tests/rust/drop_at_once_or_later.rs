// Compare with rustc: when a value with a function `drop` goes away.
#![allow(unused)]
use std::mem;

struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn make(s: &'static str) -> Noisy {
    println!("make {}", s);
    Noisy(s)
}
fn underscore_assign() {
    _ = make("a");
    println!("after a");
    let k = Noisy("k");
    _ = k;
    println!("still {}", k.0);
}

struct P {
    a: Noisy,
    b: Noisy,
}
fn let_underscore_place() {
    let x = Noisy("x");
    let _ = x;
    println!("still {}", x.0);
    let p = P { a: Noisy("pa"), b: Noisy("pb") };
    let _ = p.a;
    println!("still {}", p.a.0);
    let _y = p.b;
    println!("moved");
    let v = vec![Noisy("v1")];
    let _ = v[0];
    let _ = v;
    println!("still {}", v.len());
}

fn mem() {
    let mut a = Noisy("a");
    let old = mem::replace(&mut a, Noisy("a2"));
    println!("old {} new {}", old.0, a.0);
    let mut b = Noisy("b");
    mem::swap(&mut a, &mut b);
    println!("a {} b {}", a.0, b.0);
    let mut o = Some(Noisy("o"));
    let t = o.take();
    println!("{} {}", o.is_none(), t.is_some());
    o = Some(Noisy("o2"));
    let r = o.replace(Noisy("o3"));
    println!("replaced {}", r.is_some());
    mem::replace(&mut a, Noisy("a4"));
    println!("end");
}

struct Holder {
    n: Noisy,
    m: Option<Noisy>,
}
fn assign() {
    let mut x = Noisy("x1");
    x = Noisy("x2");
    println!("after x2");
    let mut h = Holder { n: Noisy("n1"), m: None };
    h.n = Noisy("n2");
    println!("after n2");
    h.m = Some(Noisy("m1"));
    h.m = None;
    println!("after none");
    let mut v = vec![Noisy("v0"), Noisy("v1")];
    v[0] = Noisy("v0b");
    println!("after v0b");
    v.clear();
    println!("after clear");
    v.push(Noisy("v2"));
    v.push(Noisy("v3"));
    v.truncate(1);
    println!("after truncate");
    x.0 = "renamed";
    println!("end {}", v.len());
}

fn shadow() {
    let x = Noisy("first");
    println!("one {}", x.0);
    let x = Noisy("second");
    println!("two {}", x.0);
    {
        let x = Noisy("inner");
        println!("in {}", x.0);
    }
    let x = x.0.len();
    println!("end {}", x);
}

fn main() {
    println!("-- underscore assign");
    underscore_assign();
    println!("-- let underscore place");
    let_underscore_place();
    println!("-- mem");
    mem();
    println!("-- assign");
    assign();
    println!("-- shadow");
    shadow();
}
