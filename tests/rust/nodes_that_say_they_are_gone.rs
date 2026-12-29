use std::cell::RefCell;
use std::rc::{Rc, Weak};
struct Log(Rc<RefCell<Vec<String>>>);
struct Node { name: String, log: Rc<RefCell<Vec<String>>>, kids: RefCell<Vec<Rc<Node>>>, up: RefCell<Weak<Node>> }
impl Drop for Node { fn drop(&mut self) { self.log.borrow_mut().push(format!("-{}", self.name)); } }
fn node(n: &str, log: &Rc<RefCell<Vec<String>>>) -> Rc<Node> { log.borrow_mut().push(format!("+{}", n)); Rc::new(Node { name: n.to_string(), log: Rc::clone(log), kids: RefCell::new(vec![]), up: RefCell::new(Weak::new()) }) }
fn main() {
    let log = Rc::new(RefCell::new(Vec::new()));
    {
        let root = node("root", &log);
        let kid = node("kid", &log);
        *kid.up.borrow_mut() = Rc::downgrade(&root);
        root.kids.borrow_mut().push(Rc::clone(&kid));
        println!("{}", kid.up.borrow().upgrade().map(|p| p.name.clone()).unwrap_or_default());
        drop(root);
        println!("{} {}", kid.up.borrow().upgrade().is_none(), Rc::strong_count(&kid));
    }
    println!("{:?}", log.borrow());
    let l = Log(log.clone()); println!("{}", l.0.borrow().len());
}
