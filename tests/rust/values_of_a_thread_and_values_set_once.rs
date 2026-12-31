use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::{Mutex, Once, OnceLock};
thread_local! {
    static COUNT: Cell<usize> = const { Cell::new(0) };
    /// The cache.
    pub static CACHE: RefCell<HashMap<u64, u64>> = RefCell::new(HashMap::new());
}
thread_local!(static DEPTH: Cell<i32> = Cell::new(1));
static START: Once = Once::new();
static NAMES: OnceLock<Vec<String>> = OnceLock::new();
#[derive(Debug, Default)]
struct S {
    a: Cell<i32>,
    b: RefCell<Vec<i32>>,
    w: Weak<i32>,
    m: Mutex<i32>,
    o: OnceCell<String>,
    l: OnceLock<u8>,
}
fn fib(n: u64) -> u64 {
    COUNT.with(|c| c.set(c.get() + 1));
    if n < 2 {
        return n;
    }
    if let Some(v) = CACHE.with(|c| c.borrow().get(&n).copied()) {
        return v;
    }
    let r = fib(n - 1) + fib(n - 2);
    CACHE.with(|c| c.borrow_mut().insert(n, r));
    r
}
fn main() {
    println!("{} {}", fib(30), COUNT.with(Cell::get));
    println!("{}", CACHE.with(|c| c.borrow().len()));
    CACHE.with_borrow_mut(|c| {
        c.clear();
        c.insert(1, 2);
    });
    println!("{}", CACHE.with_borrow(|c| c[&1]));
    COUNT.set(5);
    println!("{} {} {}", COUNT.get(), COUNT.replace(7), COUNT.take());
    DEPTH.with(|d| {
        if d.get() > 0 {
            d.set(d.get() * 10);
            return;
        }
        d.set(-1);
    });
    println!("{}", DEPTH.get());
    let mut ran = 0;
    for _ in 0..3 {
        START.call_once(|| {
            ran += 1;
        });
    }
    println!("{ran} {}", START.is_completed());
    println!("{:?}", NAMES.get_or_init(|| vec!["a".to_string()]));
    let s = S::default();
    println!(
        "{:?} {:?} {} {:?} {:?} {}",
        s.a.get(),
        s.b.borrow(),
        s.w.upgrade().is_none(),
        s.o.get(),
        s.l.get(),
        s.m.lock().unwrap()
    );
    let (x, y) = (Cell::new(1), Cell::new(2));
    x.swap(&y);
    println!("{} {}", x.get(), y.get());
    let r = Rc::new(5);
    let ws: Vec<Weak<i32>> = vec![Rc::downgrade(&r), Weak::new()];
    println!(
        "{:?}",
        ws.iter()
            .filter_map(Weak::upgrade)
            .map(|r| *r)
            .collect::<Vec<_>>()
    );
    println!("{}", const { 3 + 4 });
}
