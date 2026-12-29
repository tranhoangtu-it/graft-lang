use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
#[derive(Debug, Clone, PartialEq)]
struct Account { owner: String, cents: i64 }
#[derive(Debug)]
struct Node { val: i32, next: Option<Rc<RefCell<Node>>> }
struct Counter { hits: Cell<u32>, names: RefCell<Vec<String>> }
impl Counter { fn hit(&self, n: &str) { self.hits.set(self.hits.get() + 1); self.names.borrow_mut().push(n.to_string()); } }
type Link = Option<Rc<RefCell<TreeNode>>>;
#[derive(Debug)]
struct TreeNode { key: i32, left: Link, right: Link }
fn insert(link: &mut Link, key: i32) {
    match link {
        None => *link = Some(Rc::new(RefCell::new(TreeNode { key, left: None, right: None }))),
        Some(n) => { let mut n = n.borrow_mut(); if key < n.key { insert(&mut n.left, key) } else { insert(&mut n.right, key) } }
    }
}
fn walk(link: &Link, out: &mut Vec<i32>) { if let Some(n) = link { let n = n.borrow(); walk(&n.left, out); out.push(n.key); walk(&n.right, out); } }
fn depth(link: &Link) -> usize { match link { None => 0, Some(n) => 1 + depth(&n.borrow().left).max(depth(&n.borrow().right)) } }
fn main() {
    let a = Rc::new(RefCell::new(Account { owner: "ann".into(), cents: 100 }));
    let b = Rc::clone(&a);
    b.borrow_mut().cents += 50;
    a.borrow_mut().owner.push('!');
    println!("{:?} {} {}", a.borrow(), b.borrow().cents, Rc::strong_count(&a));
    println!("{:?}", b);
    { let c = b.clone(); println!("{} {}", Rc::strong_count(&c), Rc::ptr_eq(&a, &c)); }
    println!("{}", Rc::strong_count(&a));
    let second = Rc::new(RefCell::new(Node { val: 2, next: None }));
    let first = Rc::new(RefCell::new(Node { val: 1, next: Some(Rc::clone(&second)) }));
    second.borrow_mut().val = 20;
    let mut cur = Some(first.clone());
    while let Some(n) = cur { print!("{} ", n.borrow().val); cur = n.borrow().next.clone(); }
    println!();
    if let Some(n) = &first.borrow().next { println!("next {}", n.borrow().val); }
    let c = Counter { hits: Cell::new(0), names: RefCell::new(vec![]) };
    c.hit("x"); c.hit("y");
    println!("{} {:?} {}", c.hits.get(), c.names.borrow(), c.names.borrow().len());
    let mut root = None;
    for k in [5, 2, 8, 1, 9, 3] { insert(&mut root, k); }
    let mut out = vec![]; walk(&root, &mut out);
    println!("{:?} {}", out, depth(&root));
    let mut shared: HashMap<&str, Rc<RefCell<Vec<i32>>>> = HashMap::new();
    let list = Rc::new(RefCell::new(vec![1]));
    shared.insert("a", list.clone()); shared.insert("b", list.clone());
    shared["a"].borrow_mut().push(2);
    if let Some(l) = shared.get("b") { l.borrow_mut().extend([3, 4]); }
    println!("{:?} {}", list.borrow(), list.borrow().iter().sum::<i32>());
    for x in list.borrow_mut().iter_mut() { *x *= 10; }
    for x in list.borrow().iter() { print!("{} ", x); }
    println!();
    let total: i32 = shared.values().map(|l| l.borrow().len() as i32).sum();
    println!("{}", total);
    drop(shared);
    println!("{} {:?}", Rc::strong_count(&list), Rc::try_unwrap(list).unwrap().into_inner());
    let old = a.replace(Account { owner: "new".into(), cents: 0 });
    println!("{:?} {:?}", old, b.borrow());
    let is_free = a.try_borrow_mut().is_ok();
    println!("{} {}", is_free, { let _g = a.borrow(); a.try_borrow_mut().is_err() });
    let cell = Cell::new(5); let was = cell.replace(6); println!("{} {} {:?}", was, cell.take(), cell);
}
