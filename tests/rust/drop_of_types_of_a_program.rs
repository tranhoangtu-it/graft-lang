// Compare with rustc: when a value with a function `drop` goes away.
#![allow(unused)]
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct Conn {
    id: i32,
}
impl Conn {
    fn open(id: i32) -> Self {
        println!("open {}", id);
        Conn { id }
    }
    fn query(&self, q: &str) -> String {
        format!("{}:{}", self.id, q)
    }
}
impl Drop for Conn {
    fn drop(&mut self) {
        println!("close {}", self.id);
    }
}
struct Pool {
    conns: Vec<Conn>,
    spare: Option<Conn>,
}
impl Pool {
    fn take(&mut self) -> Option<Conn> {
        self.conns.pop()
    }
    fn put(&mut self, c: Conn) {
        self.conns.push(c);
    }
}
fn struct_method_chain() {
    let mut p = Pool { conns: vec![Conn::open(1), Conn::open(2)], spare: Some(Conn::open(3)) };
    println!("{}", Conn::open(9).query("temp"));
    if let Some(c) = p.take() {
        println!("{}", c.query("x"));
        p.put(c);
    }
    let c = p.take().unwrap();
    println!("{}", c.query("y"));
    p.spare = None;
    println!("spare gone");
    let q = p.spare.take();
    println!("{}", q.is_none());
    p.spare = Some(c);
    println!("end {}", p.conns.len());
}

struct Req {
    body: Option<Noisy>,
    id: i32,
}
fn handle(r: Req) -> i32 {
    match r.body {
        Some(b) => println!("body {}", b.0),
        None => println!("no body"),
    }
    println!("handled");
    r.id
}
fn match_on_field() {
    println!("{}", handle(Req { body: Some(Noisy("b")), id: 1 }));
    println!("{}", handle(Req { body: None, id: 2 }));
    let r = Req { body: Some(Noisy("c")), id: 3 };
    if let Some(ref b) = r.body {
        println!("peek {}", b.0);
    }
    if let Some(b) = r.body {
        println!("take {}", b.0);
    }
    println!("end {}", r.id);
}

fn step(n: Noisy, s: &'static str) -> Noisy {
    println!("step {} -> {}", n.0, s);
    Noisy(s)
}
fn shadow_and_reuse() {
    let n = Noisy("0");
    let n = step(n, "1");
    let n = step(n, "2");
    let mut m = step(n, "3");
    m = step(m, "4");
    m = step(m, "5");
    println!("end {}", m.0);
    let t = (step(Noisy("x"), "y"), step(Noisy("p"), "q"));
    println!("{} {}", t.0 .0, t.1 .0);
}

fn find(k: i32) -> Option<&'static str> {
    let _outer = Noisy("outer");
    for i in 0..3 {
        let _in = Noisy("in");
        match i {
            1 if k == 1 => return Some("one"),
            2 => {
                let _deep = Noisy("deep");
                if k == 2 {
                    return Some("two");
                }
            }
            _ => {}
        }
    }
    None
}
fn early_return_nested() {
    for k in 0..3 {
        println!("{:?}", find(k));
    }
}

fn unwrap_family() {
    let a = Some(Noisy("a")).unwrap_or_else(|| Noisy("never"));
    let b: Option<Noisy> = None;
    let b = b.unwrap_or_else(|| Noisy("b"));
    println!("{} {}", a.0, b.0);
    let c = Some(Noisy("c")).unwrap_or(Noisy("c unused"));
    println!("{}", c.0);
    let r: Result<Noisy, String> = Err("bad".into());
    let r = r.unwrap_or_else(|e| {
        println!("why {}", e);
        Noisy("r")
    });
    println!("{}", r.0);
    let o = Some(Noisy("o")).is_some_and(|n| n.0 == "o");
    println!("{}", o);
    let m = Some(Noisy("m")).ok_or("none").map(|n| n.0.len());
    println!("{:?}", m);
    let z = Some(Noisy("z")).and_then(|n| Some((n, 1)));
    println!("{}", z.is_some());
    let mut t = Some(Noisy("t"));
    let u = t.get_or_insert_with(|| Noisy("never")).0;
    println!("{}", u);
    t.insert(Noisy("t2"));
    println!("end");
}

fn main() {
    println!("-- struct method chain");
    struct_method_chain();
    println!("-- match on field");
    match_on_field();
    println!("-- shadow and reuse");
    shadow_and_reuse();
    println!("-- early return nested");
    early_return_nested();
    println!("-- unwrap family");
    unwrap_family();
}
