use std::collections::{BTreeMap, HashMap, VecDeque};
#[derive(Debug)]
struct N(String);
impl Drop for N {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn n(s: &str) -> N {
    N(s.to_string())
}
impl N {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn renamed(mut self, s: &str) -> N {
        self.0 = s.to_string();
        self
    }
}

struct Node {
    name: N,
    next: Option<Box<Node>>,
}
struct Stack {
    items: Vec<N>,
}
impl Stack {
    fn new() -> Self {
        Stack { items: Vec::new() }
    }
    fn push(&mut self, s: &str) -> &mut Self {
        self.items.push(n(s));
        self
    }
    fn pop(&mut self) -> Option<N> {
        self.items.pop()
    }
}
impl Drop for Stack {
    fn drop(&mut self) {
        println!("stack with {}", self.items.len());
        while let Some(x) = self.items.pop() {
            println!("popping {}", x.0);
        }
    }
}

fn two(a: N, b: N) {
    println!("two {} {}", a.0, b.0);
}
fn find(v: Vec<N>, s: &str) -> Option<N> {
    for x in v {
        if x.0 == s {
            return Some(x);
        }
    }
    None
}
fn result(ok: bool) -> Result<N, N> {
    if ok {
        Ok(n("ok"))
    } else {
        Err(n("err"))
    }
}
fn chain(ok: bool) -> Result<usize, N> {
    let v = result(ok)?;
    let l = v.len();
    println!("chained");
    Ok(l)
}
fn pick(c: bool) -> N {
    let a = n("pick a");
    let b = n("pick b");
    if c {
        a
    } else {
        b
    }
}

fn main() {
    if n("temp in if").len() > 3 {
        println!("long");
    }
    match n("temp in match").len() {
        1 => println!("one"),
        k => println!("{k}"),
    }
    let l = n("temp in let").len();
    println!("{l}");
    println!("{} {}", n("x").len(), n("yy").len());
    let (a, b) = (n("ta"), n("tb"));
    println!("{} {}", a.0, b.0);
    let a = n("shadow");
    println!("{}", a.0);
    two(n("p1"), n("p2"));
    two(b, a);
    let mut m: HashMap<i32, N> = HashMap::new();
    m.insert(1, n("m1"));
    m.insert(1, n("m1 again"));
    if let Some(old) = m.insert(1, n("m1 third")) {
        println!("old {}", old.0);
    }
    m.remove(&1);
    println!("removed");
    m.insert(2, n("m2"));
    drop(m);
    let mut bt = BTreeMap::new();
    bt.insert(2, n("b2"));
    bt.insert(1, n("b1"));
    println!("{:?}", bt.keys().collect::<Vec<_>>());
    drop(bt);
    println!(
        "{:?}",
        find(vec![n("f1"), n("f2"), n("f3")], "f2").map(|x| x.0.len())
    );
    let list = Node {
        name: n("n1"),
        next: Some(Box::new(Node {
            name: n("n2"),
            next: None,
        })),
    };
    println!("{} {}", list.name.0, list.next.as_ref().unwrap().name.0);
    drop(list);
    let mut s = Stack::new();
    s.push("s1").push("s2").push("s3");
    println!("{:?}", s.pop().map(|x| x.len()));
    drop(s);
    println!("{}", chain(true).is_ok());
    println!("{}", chain(false).is_err());
    println!("{}", pick(true).0);
    println!("{}", pick(false).0);
    let r = n("before").renamed("after");
    println!("{}", r.0);
    let mut q = VecDeque::new();
    q.push_back(n("q1"));
    q.push_back(n("q2"));
    q.push_front(n("q0"));
    q.pop_front();
    println!("queue {}", q.len());
    let v: Vec<N> = ["c1", "c2"].iter().map(|s| n(s)).collect();
    let lens: Vec<usize> = v.iter().map(|x| x.len()).collect();
    println!("{lens:?}");
    let mut names = Vec::new();
    for x in v.into_iter() {
        names.push(x.0.clone());
        println!("one");
    }
    println!("{names:?}");
    let mut i = 0;
    let got = loop {
        let t = n("loop");
        i += 1;
        if i == 2 {
            break t;
        }
    };
    println!("got {}", got.0);
    let mut held = None;
    for k in 0..3 {
        let t = n(&format!("k{k}"));
        if k == 1 {
            held = Some(t);
        }
    }
    println!("{:?}", held);
    let mut w = vec![n("z"), n("a")];
    w.sort_by(|x, y| x.0.cmp(&y.0));
    println!("{}", w[0].0);
    w[1] = n("other");
    println!("set");
    let mut keep = w;
    keep.retain(|x| x.0 != "a");
    println!("{}", keep.len());
    let x = Some(n("some"));
    let y = x.unwrap_or(n("default"));
    println!("{}", y.0);
    let z: Option<N> = None;
    let z = z.unwrap_or_else(|| n("made"));
    println!("{}", z.0);
    let mut mm: HashMap<i32, N> = HashMap::new();
    for i in 0..4 {
        mm.insert(i, n("mm"));
    }
    mm.retain(|k, _| k % 2 == 0);
    println!("{}", mm.len());
    mm.remove(&0);
    mm.remove(&2);
    {
        let _g = n("block");
    }
    println!("end");
}
