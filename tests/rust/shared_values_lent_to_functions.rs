// A function of the program that gets an `Rc` by reference gets the `Rc`, also when the library
// has functions of the same name for other values: `id`, `add`, `first`, `get`.
use std::cell::RefCell;
use std::rc::{Rc, Weak};

struct Node {
    name: String,
    up: RefCell<Weak<Node>>,
    kids: RefCell<Vec<Rc<Node>>>,
}

fn new(name: &str) -> Rc<Node> {
    Rc::new(Node {
        name: name.to_string(),
        up: RefCell::new(Weak::new()),
        kids: RefCell::new(vec![]),
    })
}

fn add(parent: &Rc<Node>, kid: &Rc<Node>) {
    *kid.up.borrow_mut() = Rc::downgrade(parent);
    parent.kids.borrow_mut().push(Rc::clone(kid));
}

fn id(node: &Rc<Node>) -> usize {
    node.name.len() * 10 + Rc::strong_count(node)
}

fn get(node: &Rc<Node>, at: usize) -> Option<Rc<Node>> {
    node.kids.borrow().get(at).cloned()
}

fn len(node: &Node) -> usize {
    1 + node.kids.borrow().iter().map(|k| len(k)).sum::<usize>()
}

fn path(node: &Rc<Node>) -> String {
    let mut at = Rc::clone(node);
    let mut out = at.name.clone();
    loop {
        let up = at.up.borrow().upgrade();
        match up {
            Some(parent) => {
                out = format!("{}/{}", parent.name, out);
                at = parent;
            }
            None => return out,
        }
    }
}

fn main() {
    let (a, b, c) = (new("a"), new("bb"), new("ccc"));
    add(&a, &b);
    add(&b, &c);
    println!("{} {} {}", path(&c), Rc::strong_count(&b), Rc::weak_count(&b));
    println!("{} {} {} {}", id(&a), id(&b), len(&a), len(&c));
    println!("{:?} {:?}", get(&a, 0).map(|n| n.name.clone()), get(&c, 0).is_none());
    let all = vec![a.clone(), b.clone()];
    for node in &all {
        println!("{} {}", node.name, id(node));
    }
    for (i, node) in all.iter().enumerate() {
        println!("{} {}", i, id(node));
    }
    println!("{}", all.iter().map(|n| id(n)).sum::<usize>());
    let mut at = &a;
    println!("{} {}", at.name, id(at));
    at = &c;
    println!("{} {}", at.name, id(at));
}
