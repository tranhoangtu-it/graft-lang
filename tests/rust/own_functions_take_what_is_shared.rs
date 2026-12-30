// Functions of a program that take what is shared, under names that the library has as well.
use std::rc::Rc; use std::cell::RefCell; use std::sync::{Arc, Mutex}; use std::collections::HashMap;
#[derive(Debug)] struct Tree { v: i32, l: Option<Rc<RefCell<Tree>>>, r: Option<Rc<RefCell<Tree>>> }
type Link = Option<Rc<RefCell<Tree>>>;
fn t(v: i32, l: Link, r: Link) -> Link { Some(Rc::new(RefCell::new(Tree { v, l, r }))) }
fn max(n: &Link) -> i32 { match n { None => i32::MIN, Some(n) => { let n = n.borrow(); n.v.max(max(&n.l)).max(max(&n.r)) } } }
fn count(n: &Link) -> usize { match n { None => 0, Some(n) => 1 + count(&n.borrow().l) + count(&n.borrow().r) } }
fn sum(n: &Link) -> i32 { n.as_ref().map_or(0, |n| n.borrow().v + sum(&n.borrow().l) + sum(&n.borrow().r)) }
fn insert(m: &Arc<Mutex<HashMap<String, i32>>>, k: &str, v: i32) { m.lock().unwrap().insert(k.to_string(), v); }
fn get(m: &Arc<Mutex<HashMap<String, i32>>>, k: &str) -> Option<i32> { m.lock().unwrap().get(k).copied() }
fn push(v: Rc<RefCell<Vec<i32>>>, x: i32) { v.borrow_mut().push(x); }
fn size(v: &Rc<RefCell<Vec<i32>>>) -> usize { v.borrow().len() * 10 }
fn first(v: &Rc<Vec<i32>>) -> i32 { v[0] + Rc::strong_count(v) as i32 }
fn main() {
    let root = t(5, t(9, None, None), t(3, t(1, None, None), None));
    println!("{} {} {}", max(&root), count(&root), sum(&root));
    let m = Arc::new(Mutex::new(HashMap::new())); insert(&m, "a", 1); insert(&m, "a", 2); println!("{:?} {:?}", get(&m, "a"), get(&m, "b"));
    let v = Rc::new(RefCell::new(vec![1])); push(v.clone(), 2); push(Rc::clone(&v), 3); println!("{} {:?}", size(&v), v.borrow());
    let w = Rc::new(vec![4, 5]); let w2 = Rc::clone(&w); println!("{} {}", first(&w), first(&w2));
}
