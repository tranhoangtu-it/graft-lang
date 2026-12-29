use std::rc::Rc;
struct Guard(i32);
impl Drop for Guard { fn drop(&mut self) { println!("drop {}", self.0); } }
fn show(g: Rc<Guard>) { println!("show {}", g.0); }
fn main() {
    let a = Rc::new(Guard(1));
    show(a.clone()); show(Rc::clone(&a));
    let v = vec![a.clone(), a.clone(), Rc::new(Guard(2))];
    println!("{}", v.len());
    let mut w = v; w.pop(); println!("popped"); w.clear(); println!("cleared");
}
