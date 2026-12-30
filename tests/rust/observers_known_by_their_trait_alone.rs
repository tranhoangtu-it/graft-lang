use std::cell::RefCell;
use std::rc::{Rc, Weak};
trait Observer { fn notify(&mut self, e: &str); fn count(&self) -> usize { 0 } }
struct Counter { n: usize, name: String }
impl Observer for Counter { fn notify(&mut self, e: &str) { self.n += e.len(); } fn count(&self) -> usize { self.n } }
struct Logger { lines: Vec<String> }
impl Observer for Logger { fn notify(&mut self, e: &str) { self.lines.push(format!("log: {e}")); } fn count(&self) -> usize { self.lines.len() } }
impl Drop for Counter { fn drop(&mut self) { println!("drop counter {} {}", self.name, self.n); } }
struct Subject { observers: Vec<Weak<RefCell<dyn Observer>>>, strong: Vec<Rc<RefCell<dyn Observer>>> }
impl Subject {
    fn new() -> Self { Subject { observers: Vec::new(), strong: vec![] } }
    fn attach(&mut self, o: &Rc<RefCell<dyn Observer>>) { self.observers.push(Rc::downgrade(o)); }
    fn keep(&mut self, o: Rc<RefCell<dyn Observer>>) { self.strong.push(o); }
    fn notify(&self, e: &str) {
        for o in &self.observers { if let Some(o) = o.upgrade() { o.borrow_mut().notify(e); } else { println!("gone"); } }
        for o in &self.strong { o.borrow_mut().notify(e); }
    }
}
fn main() {
    let counter = Rc::new(RefCell::new(Counter { n: 0, name: "c1".to_string() }));
    let logger = Rc::new(RefCell::new(Logger { lines: vec![] }));
    let mut s = Subject::new();
    let as_dyn: Rc<RefCell<dyn Observer>> = counter.clone();
    s.attach(&as_dyn);
    println!("{} {}", Rc::strong_count(&counter), Rc::weak_count(&counter));
    s.keep(logger.clone());
    s.keep(counter.clone());
    println!("{} {}", Rc::strong_count(&counter), Rc::strong_count(&logger));
    s.notify("hello");
    s.notify("bye");
    println!("{} {:?}", counter.borrow().n, logger.borrow().lines);
    drop(as_dyn);
    println!("{}", Rc::strong_count(&counter));
    s.strong.clear();
    println!("{}", Rc::strong_count(&counter));
    drop(counter);
    s.notify("x");
    println!("{}", s.observers[0].upgrade().is_none());
    println!("end");
}
