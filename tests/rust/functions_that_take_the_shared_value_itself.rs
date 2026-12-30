// Functions and methods that take the `Rc` or the `Arc` itself, also under a name that a function
// of the library has: `fn walk(node: &Rc<Node>)`, `fn add(self: &Rc<Self>, ..)`.
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};
use std::thread;

struct Node {
    name: String,
    size: u64,
    up: RefCell<Weak<Node>>,
    kids: RefCell<Vec<Rc<Node>>>,
}

impl Node {
    fn new(name: &str, size: u64) -> Rc<Node> {
        let (up, kids) = (RefCell::new(Weak::new()), RefCell::new(vec![]));
        Rc::new(Node { name: name.to_string(), size, up, kids })
    }
    fn add(self: &Rc<Self>, name: &str, size: u64) -> Rc<Node> {
        let kid = Node::new(name, size);
        *kid.up.borrow_mut() = Rc::downgrade(self);
        self.kids.borrow_mut().push(Rc::clone(&kid));
        kid
    }
    fn root(self: &Rc<Self>) -> Rc<Node> {
        match self.up.borrow().upgrade() {
            Some(up) => up.root(),
            None => Rc::clone(self),
        }
    }
    fn walk(self: &Rc<Self>, depth: usize) {
        println!("{}{}", "  ".repeat(depth), self.name);
        for kid in self.kids.borrow().iter() {
            kid.walk(depth + 1);
        }
    }
    fn path(&self) -> String {
        match self.up.borrow().upgrade() {
            Some(up) => format!("{}/{}", up.path(), self.name),
            None => self.name.clone(),
        }
    }
}

fn walk(node: &Rc<Node>, out: &mut Vec<(String, u64)>) {
    out.push((node.path(), sum(node)));
    for kid in node.kids.borrow().iter() {
        walk(kid, out);
    }
}

fn sum(node: &Rc<Node>) -> u64 {
    node.size + node.kids.borrow().iter().map(|k| sum(k)).sum::<u64>()
}

fn find(node: &Rc<Node>, name: &str) -> Option<Rc<Node>> {
    if node.name == name {
        return Some(Rc::clone(node));
    }
    for kid in node.kids.borrow().iter() {
        if let Some(found) = find(kid, name) {
            return Some(found);
        }
    }
    None
}

struct Pool {
    jobs: Mutex<Vec<u32>>,
    done: Mutex<u32>,
}

impl Pool {
    fn push(self: &Arc<Self>, job: u32) -> &Arc<Self> {
        self.jobs.lock().unwrap().push(job);
        self
    }
    fn run(self: &Arc<Self>, n: usize) {
        let mut threads = Vec::new();
        for _ in 0..n {
            let pool = Arc::clone(self);
            threads.push(thread::spawn(move || loop {
                let job = pool.jobs.lock().unwrap().pop();
                match job {
                    Some(job) => *pool.done.lock().unwrap() += job,
                    None => break,
                }
            }));
        }
        for t in threads {
            t.join().unwrap();
        }
    }
}

fn remove(list: &Arc<Mutex<Vec<u32>>>) -> Option<u32> {
    list.lock().unwrap().pop()
}

fn main() {
    let root = Node::new("root", 1);
    let usr = root.add("usr", 20);
    let bin = usr.add("bin", 300);
    root.add("tmp", 4000);
    root.walk(0);
    let mut out = Vec::new();
    walk(&root, &mut out);
    for (path, size) in &out {
        println!("{path} {size}");
    }
    println!("{} {}", bin.root().name, Rc::ptr_eq(&bin.root(), &root));
    println!("{:?}", find(&root, "tmp").map(|n| n.path()));
    println!("{:?} {}", find(&usr, "tmp").map(|n| n.path()), Rc::strong_count(&usr));

    let pool = Arc::new(Pool { jobs: Mutex::new(vec![]), done: Mutex::new(0) });
    for job in 1..=9 {
        pool.push(job);
    }
    pool.push(10).push(45);
    pool.run(3);
    println!("{} {}", pool.done.lock().unwrap(), Arc::strong_count(&pool));
    let list = Arc::new(Mutex::new(vec![1, 2]));
    println!("{:?} {:?}", remove(&list), list.lock().unwrap());
}
