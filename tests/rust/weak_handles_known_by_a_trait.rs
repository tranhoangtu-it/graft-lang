use std::rc::{Rc, Weak}; use std::cell::{Cell, RefCell};
trait Node { fn id(&self) -> u32; fn parent(&self) -> Option<Rc<dyn Node>>; }
struct Leaf { id: u32, up: RefCell<Weak<dyn Node>>, seen: Cell<u32> }
struct Tree { id: u32, kids: RefCell<Vec<Rc<dyn Node>>> }
impl Node for Leaf { fn id(&self) -> u32 { self.seen.set(self.seen.get() + 1); self.id } fn parent(&self) -> Option<Rc<dyn Node>> { self.up.borrow().upgrade() } }
impl Node for Tree { fn id(&self) -> u32 { self.id } fn parent(&self) -> Option<Rc<dyn Node>> { None } }
fn main() {
    let tree = Rc::new(Tree { id: 1, kids: RefCell::new(Vec::new()) });
    let weak: Weak<Tree> = Rc::downgrade(&tree);
    let leaf = Rc::new(Leaf { id: 2, up: RefCell::new(weak.clone()), seen: Cell::new(0) });
    tree.kids.borrow_mut().push(leaf.clone());
    for k in tree.kids.borrow().iter() { println!("{} {}", k.id(), k.parent().map(|p| p.id()).unwrap_or(0)); }
    println!("{} {} {}", Rc::strong_count(&tree), Rc::weak_count(&tree), leaf.seen.get());
    println!("{}", Rc::strong_count(&leaf));
    let up: Weak<dyn Node> = weak;
    drop(tree);
    println!("{} {}", up.upgrade().is_none(), leaf.parent().is_none());
}