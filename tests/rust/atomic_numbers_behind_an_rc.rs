use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;
struct Shared { hits: AtomicI32 }
fn hit(s: &Shared) { s.hits.fetch_add(100, Ordering::SeqCst); }
fn main() {
    let a = Rc::new(Shared { hits: AtomicI32::new(0) });
    let b = Rc::clone(&a);
    a.hits.fetch_add(1, Ordering::SeqCst);
    b.hits.fetch_add(10, Ordering::SeqCst);
    hit(&a); hit(&b);
    println!("a1 {} {}", a.hits.load(Ordering::SeqCst), b.hits.load(Ordering::SeqCst));
    let m = Rc::new(Mutex::new(vec![1]));
    let m2 = Rc::clone(&m);
    m2.lock().unwrap().push(2);
    println!("a2 {:?}", m.lock().unwrap());
    let n = AtomicI32::new(5);
    let r = &n;
    r.store(6, Ordering::SeqCst);
    println!("a3 {}", n.load(Ordering::SeqCst));
    let list = vec![Rc::clone(&a), Rc::clone(&a)];
    list[0].hits.fetch_add(1000, Ordering::SeqCst);
    println!("a4 {} {}", list[1].hits.load(Ordering::SeqCst), a.hits.load(Ordering::SeqCst));
}
