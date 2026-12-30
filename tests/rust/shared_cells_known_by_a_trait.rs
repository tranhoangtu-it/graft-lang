use std::rc::Rc; use std::cell::RefCell; use std::fmt; use std::fmt::Display;
trait Animal: fmt::Debug { fn say(&self) -> String; fn grow(&mut self) {} }
#[derive(Debug, Clone, PartialEq)] struct Dog { age: u8 }
#[derive(Debug)] struct Cat;
impl Animal for Dog { fn say(&self) -> String { format!("woof{}", self.age) } fn grow(&mut self) { self.age += 1; } }
impl Animal for Cat { fn say(&self) -> String { "miau".into() } }
#[derive(Debug)] struct Zoo { all: Vec<Rc<RefCell<dyn Animal>>>, star: Option<Rc<RefCell<dyn Animal>>> }
fn wrap<T: Animal + 'static>(a: T) -> Rc<RefCell<dyn Animal>> { Rc::new(RefCell::new(a)) }
fn shown(all: &[Rc<dyn Display>]) -> String { all.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(",") }
fn main() {
    let d = Rc::new(RefCell::new(Dog { age: 1 }));
    let mut z = Zoo { all: vec![], star: None };
    z.all.push(d.clone()); z.all.push(Rc::new(RefCell::new(Cat))); z.all.push(wrap(Dog { age: 9 }));
    z.star = Some(d.clone());
    for a in &z.all { a.borrow_mut().grow(); }
    if let Some(s) = &z.star { s.borrow_mut().grow(); }
    println!("{:?}", z.all.iter().map(|a| a.borrow().say()).collect::<Vec<_>>());
    println!("{:?}", d.borrow());
    println!("{:?}", z.star);
    println!("{}", d.borrow().age);
    let n = Rc::new(5); let s = Rc::new(String::from("x"));
    println!("{} {} {}", shown(&[n.clone(), s.clone(), Rc::new(1.5)]), Rc::strong_count(&n), Rc::strong_count(&s));
    let held = d.borrow_mut();
    println!("{}", z.all[0].try_borrow().is_err());
    drop(held);
    println!("{}", z.all[0].try_borrow().is_ok());
}