// Constructors and functions of `Rc`, `Box`, `Cell`, `RefCell` and locks that are given by name.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex, RwLock};

fn main() {
    let cells: Vec<Cell<i32>> = (1..4).map(Cell::new).collect();
    cells[0].set(9);
    println!("{:?} {}", cells, cells.iter().map(Cell::get).sum::<i32>());
    let lists: Vec<RefCell<String>> =
        ["a", "b"].iter().map(|s| s.to_string()).map(RefCell::new).collect();
    lists[1].borrow_mut().push('c');
    println!("{lists:?}");
    let shared: Vec<Rc<i32>> = vec![1, 2].into_iter().map(Rc::new).collect();
    let again: Vec<Rc<i32>> = shared.iter().map(Rc::clone).collect();
    println!("{shared:?} {}", Rc::strong_count(&again[0]));
    println!("{:?}", shared.iter().map(Rc::strong_count).collect::<Vec<_>>());
    let boxed: Vec<Box<i32>> = (0..3).map(Box::new).collect();
    println!("{boxed:?} {:?}", Some(4).map(Box::new));
    let one = Some(4).map(Cell::new);
    if let Some(c) = &one {
        c.set(5);
    }
    println!("{one:?}");
    let locks: Vec<RwLock<u8>> = vec![1u8, 2].into_iter().map(RwLock::new).collect();
    *locks[1].write().unwrap() += 1;
    println!("{}", *locks[1].read().unwrap());
    let totals: Vec<Arc<Mutex<u64>>> = (0..3).map(|n| Arc::new(Mutex::new(n))).collect();
    let copies: Vec<Arc<Mutex<u64>>> = totals.iter().map(Arc::clone).collect();
    for m in &copies {
        *m.lock().unwrap() += 10;
    }
    println!("{:?}", totals.iter().map(|m| *m.lock().unwrap()).collect::<Vec<_>>());
}
