use std::cell::{Cell, RefCell};
fn ids() -> impl Fn() -> u32 { let next = Cell::new(1); move || { let n = next.get(); next.set(n + 1); n } }
fn memo() -> Box<dyn Fn(u64) -> u64> { let seen = RefCell::new(Vec::new()); Box::new(move |x| { seen.borrow_mut().push(x); seen.borrow().iter().sum() }) }
fn main() {
    let a = ids(); let b = ids();
    println!("{} {} {}", a(), a(), b());
    let m = memo(); println!("{} {} {}", m(1), m(2), m(3));
}
