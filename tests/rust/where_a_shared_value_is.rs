use std::collections::HashSet;
use std::rc::Rc;
struct Node {
    v: i32,
    next: Option<Rc<Node>>,
}
fn all(n: &Rc<Node>, out: &mut Vec<*const Node>) {
    out.push(Rc::as_ptr(n));
    if let Some(m) = &n.next {
        all(m, out);
    }
}
fn main() {
    let a = Rc::new(5);
    let b = Rc::clone(&a);
    let c = Rc::new(5);
    println!(
        "{} {}",
        Rc::as_ptr(&a) == Rc::as_ptr(&b),
        Rc::as_ptr(&a) == Rc::as_ptr(&c)
    );
    let tail = Rc::new(Node { v: 1, next: None });
    let x = Rc::new(Node {
        v: 2,
        next: Some(tail.clone()),
    });
    let y = Rc::new(Node {
        v: 3,
        next: Some(tail.clone()),
    });
    let mut p = Vec::new();
    all(&x, &mut p);
    let mut q = Vec::new();
    all(&y, &mut q);
    let seen: HashSet<*const Node> = p.iter().copied().collect();
    println!(
        "{} {} {}",
        q.iter().filter(|n| seen.contains(n)).count(),
        p.len(),
        x.v + y.v + tail.v
    );
}
