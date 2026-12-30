use std::rc::Rc; use std::collections::HashMap; use std::cell::RefCell;
trait Plugin { fn run(&self, x: i64) -> i64; fn name(&self) -> &str; }
struct Add { by: i64, calls: RefCell<i64> }
struct Mul { by: i64 }
impl Plugin for Add { fn run(&self, x: i64) -> i64 { *self.calls.borrow_mut() += 1; x + self.by } fn name(&self) -> &str { "add" } }
impl Plugin for Mul { fn run(&self, x: i64) -> i64 { x * self.by } fn name(&self) -> &str { "mul" } }
struct Registry { by_name: HashMap<String, Rc<dyn Plugin>>, order: Vec<Rc<dyn Plugin>> }
impl Registry {
    fn add<P: Plugin + 'static>(&mut self, p: Rc<P>) { self.by_name.insert(p.name().to_string(), p.clone()); self.order.push(p); }
    fn get(&self, n: &str) -> Option<Rc<dyn Plugin>> { self.by_name.get(n).cloned() }
    fn run(&self, x: i64) -> i64 { self.order.iter().fold(x, |a, p| p.run(a)) }
}
fn main() {
    let add = Rc::new(Add { by: 3, calls: RefCell::new(0) });
    let mut r = Registry { by_name: HashMap::new(), order: Vec::new() };
    r.add(add.clone()); r.add(Rc::new(Mul { by: 2 })); r.order.push(add.clone());
    println!("{} {}", r.run(1), add.calls.borrow());
    if let Some(p) = r.get("mul") { println!("{} {}", p.name(), p.run(21)); }
    println!("{:?} {}", r.get("nix").is_none(), Rc::strong_count(&add));
    let p: Rc<dyn Plugin> = if r.order.len() > 2 { add.clone() } else { Rc::new(Mul { by: 9 }) };
    println!("{} {}", p.run(1), Rc::strong_count(&add));
    let q: Rc<dyn Plugin> = match r.order.len() { 3 => add, _ => Rc::new(Mul { by: 9 }) };
    println!("{} {}", q.run(1), Rc::strong_count(&q));
    r.by_name.remove("add"); r.order.retain(|p| p.name() != "add");
    println!("{}", Rc::strong_count(&q));
}