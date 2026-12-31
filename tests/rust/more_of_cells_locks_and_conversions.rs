use std::cell::{Cell, RefCell};
use std::sync::{Arc, Mutex, RwLock, TryLockError};
type Op = fn(i32) -> i32;
fn dbl(x: i32) -> i32 {
    x * 2
}
trait Stage {
    fn run(&self) -> i32;
}
struct Tail(i32);
impl Stage for Tail {
    fn run(&self) -> i32 {
        self.0
    }
}
type Boxed = Box<dyn Stage>;
fn make(n: i32) -> Option<Boxed> {
    Some(n)
        .filter(|n| *n > 0)
        .map(|n| Box::new(Tail(n)) as Boxed)
}
fn make2(n: i32) -> Option<Box<dyn Stage>> {
    Some(n).map(|n| Box::new(Tail(n)) as _)
}
fn main() {
    let r = RefCell::new(3);
    println!("{} {}", r.replace(4), r.take());
    {
        let mut b = r.borrow_mut();
        *b += 1;
    }
    println!("{} {}", r.replace_with(|x| *x * 2 + 5), r.borrow());
    let (a, b) = (RefCell::new(vec![1]), RefCell::new(vec![2, 3]));
    a.swap(&b);
    println!("{:?} {:?}", a.borrow(), b.borrow());
    let c = Cell::new(vec![1]);
    let v = c.take();
    println!("{v:?} {}", c.into_inner().len());
    let ops: Vec<Op> = vec![dbl, |x| x + 1, dbl as fn(i32) -> i32, dbl as Op];
    println!("{}", ops.iter().fold(1, |a, f| f(a)));
    println!(
        "{} {} {}",
        make(4).unwrap().run(),
        make(-1).is_none(),
        make2(7).unwrap().run()
    );
    let m = Arc::new(Mutex::new(1));
    {
        let g = m.lock().unwrap();
        match m.try_lock() {
            Ok(_) => println!("ok"),
            Err(TryLockError::WouldBlock) => println!("busy {}", *g),
            Err(TryLockError::Poisoned(_)) => println!("bad"),
        }
    }
    match m.try_lock() {
        Ok(mut g) => {
            *g += 1;
            println!("got {g}")
        }
        Err(e) => println!("{e}"),
    };
    let l = RwLock::new(5);
    {
        let _r = l.read().unwrap();
        println!("{} {}", l.try_read().is_ok(), l.try_write().is_err());
        if let Err(e) = l.try_write() {
            println!("{e}");
        };
    }
}
