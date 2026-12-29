use std::cell::RefCell;
use std::rc::Rc;
fn main() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = Rc::clone(&log);
    let f: Box<dyn Fn(i32)> = Box::new(move |x| l.borrow_mut().push(x));
    f(1); f(2);
    println!("{:?}", log.borrow());
}
