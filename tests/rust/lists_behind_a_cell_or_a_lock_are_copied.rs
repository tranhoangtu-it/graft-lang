// What is collected out of a cell or a lock, or copied with `to_vec`, stays there as well.
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, RwLock};
#[derive(Debug, Clone, PartialEq)]
struct P { n: i32, s: String }
fn total(v: &[i32]) -> i32 { v.iter().sum() }
struct Bag { items: Rc<RefCell<Vec<P>>> }
impl Bag { fn all(&self) -> Vec<P> { self.items.borrow().iter().cloned().collect() } }
fn main() {
    let c = Rc::new(RefCell::new(vec![1, 2, 3]));
    let d = Rc::clone(&c);
    let a: Vec<_> = c.borrow().iter().cloned().collect();
    let b: Vec<i32> = c.borrow().iter().copied().collect();
    let e = c.borrow().to_vec();
    let f = c.borrow_mut().to_vec();
    d.borrow_mut().push(4);
    println!("{:?} {:?} {:?} {:?} {:?} {}", a, b, e, f, c, total(&c.borrow().to_vec()));
    println!("{}", total(&c.borrow().iter().cloned().collect::<Vec<_>>()));
    let bag = Bag { items: Rc::new(RefCell::new(vec![P { n: 1, s: "a".into() }])) };
    let x = bag.all();
    bag.items.borrow_mut()[0].n = 5;
    println!("{:?} {:?}", x, bag.all());
    let m = Arc::new(Mutex::new(vec!["a".to_string()]));
    let y: Vec<String> = m.lock().unwrap().iter().cloned().collect();
    m.lock().unwrap().push("b".to_string());
    let z = m.lock().unwrap().to_vec();
    println!("{:?} {:?} {:?}", y, z, m.lock().unwrap());
    let l = RwLock::new(vec![1.5, 2.5]);
    let w: Vec<f64> = l.read().unwrap().iter().cloned().collect();
    l.write().unwrap().push(3.5);
    let q = l.read().unwrap().to_vec();
    println!("{:?} {:?} {:?}", w, q, l.read().unwrap());
    let held = l.read().unwrap();
    let h = held.to_vec();
    println!("{:?} {:?}", h, held);
}
