use std::cell::RefCell; use std::fmt; use std::rc::Rc;
struct Node { v: i32, next: Option<Rc<RefCell<Node>>> }
impl fmt::Debug for Node { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { let mut d = f.debug_struct("Node"); d.field("v", &self.v); match &self.next { Some(n) => { d.field("next", &n.borrow().v); } None => { d.field("next", &"end"); } } d.finish() } }
struct Tree { l: Option<Box<Tree>>, v: u8, r: Option<Box<Tree>> }
impl fmt::Debug for Tree { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { if self.l.is_none() && self.r.is_none() { return write!(f, "{}", self.v); } f.debug_tuple("T").field(&self.l).field(&self.v).field(&self.r).finish() } }
struct Loud(i32); impl Drop for Loud { fn drop(&mut self) { println!("drop {:?}", self); } } impl fmt::Debug for Loud { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "Loud<{}>", self.0) } }
fn main() {
    let a = Rc::new(RefCell::new(Node { v: 1, next: None })); let b = Node { v: 2, next: Some(a.clone()) };
    println!("{:?} {:?} {:#?}", a.borrow(), b, b); a.borrow_mut().v = 7; println!("{:?}", b);
    let t = Tree { l: Some(Box::new(Tree { l: None, v: 1, r: None })), v: 2, r: None }; println!("{:?} {:#?}", t, t);
    let v = vec![Loud(1), Loud(2)]; println!("{:?} {:?}", v, v.iter().map(|l| format!("{:?}", l)).collect::<Vec<_>>().join("|"));
}
