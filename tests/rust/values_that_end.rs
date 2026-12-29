struct Noisy(&'static str);
impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
struct Unit;
impl Drop for Unit {
    fn drop(&mut self) {
        println!("drop unit");
    }
}
struct Pair {
    a: Noisy,
    b: Noisy,
    n: i32,
}
struct Outer {
    name: String,
    inner: Pair,
}
impl Drop for Outer {
    fn drop(&mut self) {
        println!("outer {} {}", self.name, self.inner.n);
        self.inner.n = 0;
        self.name.push('!');
    }
}
#[allow(dead_code)]
enum Slot {
    Empty,
    Full(Noisy),
    Two { x: Noisy, y: i32 },
}
enum Loud {
    A(i32),
    B(String),
}
impl Drop for Loud {
    fn drop(&mut self) {
        match self {
            Loud::A(n) => println!("loud a {n}"),
            Loud::B(s) => println!("loud b {s}"),
        }
    }
}
trait Shape {
    fn area(&self) -> f64;
}
struct Sq(f64, Noisy);
impl Shape for Sq {
    fn area(&self) -> f64 {
        self.0 * self.0
    }
}
struct Gen<T> {
    v: T,
}
impl<T> Drop for Gen<T> {
    fn drop(&mut self) {
        println!("gen");
    }
}

fn take(n: Noisy) {
    println!("took {}", n.0);
}
fn pass(n: Noisy) -> Noisy {
    println!("pass");
    n
}
fn make(s: &'static str) -> Noisy {
    let _t = Noisy("temp in make");
    Noisy(s)
}
fn early(x: i32) -> i32 {
    let _a = Noisy("early a");
    if x > 0 {
        return x;
    }
    let _b = Noisy("early b");
    x - 1
}
fn question(x: Option<i32>) -> Option<i32> {
    let _q = Noisy("question");
    let y = x?;
    let _r = Noisy("after question");
    Some(y + 1)
}
fn maybe(c: bool) {
    let n = Noisy("maybe");
    if c {
        take(n);
    }
    println!("end of maybe");
}

fn main() {
    let _first = Noisy("first");
    let _second = Noisy("second");
    {
        let _in = Noisy("inner scope");
        println!("in scope");
    }
    take(Noisy("arg"));
    let p = pass(Noisy("passed"));
    println!("got {}", p.0);
    let _ = Noisy("underscore");
    println!("after underscore");
    let m = make("made");
    drop(m);
    println!("after drop");
    println!("{}", early(1));
    println!("{}", early(0));
    println!("{:?} {:?}", question(Some(1)), question(None));
    maybe(true);
    maybe(false);
    for i in 0..3 {
        let _l = Noisy("loop");
        if i == 1 {
            continue;
        }
        println!("round {i}");
    }
    let v = vec![Noisy("v1"), Noisy("v2"), Noisy("v3")];
    println!("{}", v.len());
    drop(v);
    let mut w = vec![Noisy("w1"), Noisy("w2"), Noisy("w3")];
    let x = w.remove(1);
    println!("removed {}", x.0);
    w.pop();
    println!("popped");
    w.push(Noisy("w4"));
    w.truncate(1);
    println!("truncated");
    w.clear();
    println!("cleared");
    let mut o = Some(Noisy("opt"));
    if let Some(n) = &o {
        println!("see {}", n.0);
    }
    let t = o.take();
    println!("{} {}", o.is_none(), t.is_some());
    o = Some(Noisy("opt2"));
    o = None;
    println!("none {}", o.is_none());
    let mut a = Noisy("old");
    a = Noisy("new");
    println!("assigned {}", a.0);
    let old = std::mem::replace(&mut a, Noisy("newer"));
    println!("replaced {}", old.0);
    let out = Outer {
        name: "o".to_string(),
        inner: Pair {
            a: Noisy("pa"),
            b: Noisy("pb"),
            n: 7,
        },
    };
    println!("{}", out.inner.a.0);
    drop(out);
    let s = [
        Slot::Empty,
        Slot::Full(Noisy("full")),
        Slot::Two {
            x: Noisy("two"),
            y: 1,
        },
    ];
    println!("{}", s.len());
    let b: Box<dyn Shape> = Box::new(Sq(2.0, Noisy("sq")));
    println!("{}", b.area());
    drop(b);
    let shapes: Vec<Box<dyn Shape>> = vec![
        Box::new(Sq(1.0, Noisy("s1"))),
        Box::new(Sq(3.0, Noisy("s2"))),
    ];
    println!("{}", shapes.iter().map(|s| s.area()).sum::<f64>());
    let _l = Loud::A(3);
    let _k = Loud::B("text".to_string());
    let g = Gen { v: Noisy("in gen") };
    println!("{}", g.v.0);
    let _u = Unit;
    let c = Noisy("captured");
    let f = move || println!("lambda {}", c.0);
    f();
    println!("end of main");
}
