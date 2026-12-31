use std::cell::{Cell, RefCell, OnceCell};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
static N: AtomicUsize = AtomicUsize::new(0);
static SEEN: AtomicBool = AtomicBool::new(false);
thread_local! {
    static A: Cell<i32> = const { Cell::new(0) };
    static LOG: RefCell<Vec<i32>> = RefCell::new(Vec::new());
}
fn next() -> i32 { A.with(|a| { a.set(a.get() + 1); a.get() }) }
fn count() -> usize { N.fetch_add(1, Ordering::SeqCst) }
fn first() -> bool { !SEEN.swap(true, Ordering::Relaxed) }
fn note(x: i32) -> i32 { LOG.with(|l| l.borrow_mut().push(x)); x }
fn note_too(x: i32) -> i32 { LOG.with_borrow_mut(|l| l.push(x * 10)); x }
fn raise(n: &AtomicUsize) -> usize { n.fetch_max(40, Ordering::SeqCst) }
fn kept(c: &OnceCell<i32>) -> i32 { *c.get_or_init(|| { println!("made"); 5 }) }
fn main() {
    next();
    count();
    first();
    raise(&N);
    let c = OnceCell::new();
    kept(&c);
    kept(&c);
    println!("{} {} {}", next(), count(), first());
    let v = [1, 2, 3, 4];
    let two: Vec<i32> = v.iter().map(|x| note(*x)).take(2).collect();
    let any = v.iter().map(|&x| note_too(x)).any(|x| x == 3);
    let n = v.iter().map(|x| { N.fetch_add(1, Ordering::SeqCst); x * 2 }).position(|x| x == 4);
    let all = v.iter().map(|_| count()).zip(v.iter().map(|&x| note(x))).all(|(a, b)| a < 45 && b < 3);
    LOG.with_borrow(|l| println!("{l:?}"));
    println!("{two:?} {any} {n:?} {all} {}", N.load(Ordering::SeqCst));
}
