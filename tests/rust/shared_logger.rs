use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct Logger {
    lines: RefCell<Vec<String>>,
    count: Cell<u32>,
}

impl Logger {
    fn log(&self, line: &str) {
        self.count.set(self.count.get() + 1);
        self.lines.borrow_mut().push(format!("[{}] {}", self.count.get(), line));
    }
}

struct Service {
    name: String,
    logger: Rc<Logger>,
}

impl Service {
    fn work(&self) { self.logger.log(&format!("{} works", self.name)); }
}

fn main() {
    let logger = Rc::new(Logger { lines: RefCell::new(Vec::new()), count: Cell::new(0) });
    let a = Service { name: "A".into(), logger: Rc::clone(&logger) };
    let b = Service { name: "B".into(), logger: logger.clone() };
    a.work();
    b.work();
    a.work();
    println!("{}", logger.count.get());
    for l in logger.lines.borrow().iter() { println!("{}", l); }
    println!("{}", Rc::strong_count(&logger));
    drop(a);
    println!("{}", Rc::strong_count(&logger));
}
