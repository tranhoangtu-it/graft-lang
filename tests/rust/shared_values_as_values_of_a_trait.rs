use std::rc::Rc;
use std::sync::{Arc, Mutex, RwLock};
trait Shape { fn area(&self) -> f64; fn name(&self) -> String { "shape".to_string() } }
#[derive(Debug)]
struct Sq(f64);
struct Circle { r: f64 }
impl Shape for Sq { fn area(&self) -> f64 { self.0 * self.0 } fn name(&self) -> String { "sq".into() } }
impl Shape for Circle { fn area(&self) -> f64 { 3.0 * self.r * self.r } }
impl Drop for Sq { fn drop(&mut self) { println!("drop sq {}", self.0); } }
struct Holder { shape: Rc<dyn Shape>, other: Option<Rc<dyn Shape>> }
fn give(s: &Rc<Sq>) -> Rc<dyn Shape> { s.clone() }
fn maybe(s: &Rc<Sq>, on: bool) -> Option<Rc<dyn Shape>> { if on { Some(s.clone()) } else { None } }
fn total(all: &[Rc<dyn Shape>]) -> f64 { all.iter().map(|s| s.area()).sum() }
trait Count { fn add(&mut self, n: i32); fn get(&self) -> i32; }
struct C(i32);
impl Count for C { fn add(&mut self, n: i32) { self.0 += n; } fn get(&self) -> i32 { self.0 } }
fn main() {
    let sq = Rc::new(Sq(2.0));
    let h = Holder { shape: sq.clone(), other: Some(sq.clone()) };
    println!("{} {}", h.shape.area(), h.other.as_ref().map(|o| o.name()).unwrap_or_default());
    println!("count {}", Rc::strong_count(&sq));
    let list: Vec<Rc<dyn Shape>> = vec![sq.clone(), Rc::new(Circle { r: 1.0 }), give(&sq)];
    println!("{} {}", total(&list), Rc::strong_count(&sq));
    let copy = list.clone();
    println!("{} {}", copy.len(), Rc::strong_count(&sq));
    println!("{}", Rc::ptr_eq(&list[0], &list[2]));
    println!("{}", Rc::ptr_eq(&list[0], &list[1]));
    if let Some(m) = maybe(&sq, true) { println!("{} {}", m.name(), Rc::strong_count(&m)); }
    println!("{}", maybe(&sq, false).is_none());
    drop(copy); drop(list);
    println!("{}", Rc::strong_count(&sq));
    drop(h);
    println!("{:?} {}", sq, Rc::strong_count(&sq));
    let m = Arc::new(Mutex::new(C(1)));
    let d: Arc<Mutex<dyn Count>> = m.clone();
    d.lock().unwrap().add(5);
    m.lock().unwrap().add(10);
    println!("{} {}", d.lock().unwrap().get(), Arc::strong_count(&m));
    let r = Arc::new(RwLock::new(C(1)));
    let e = r.clone() as Arc<RwLock<dyn Count>>;
    e.write().unwrap().add(5);
    println!("{} {}", r.read().unwrap().get(), e.read().unwrap().get());
}
