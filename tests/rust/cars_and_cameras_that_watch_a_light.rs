use std::cell::RefCell; use std::rc::Rc; use std::collections::VecDeque;
#[derive(Debug, Clone, Copy, PartialEq, Eq)] enum Signal { Red, Green, Yellow }
trait Observer { fn update(&self, s: Signal); }
trait Subject { fn attach(&mut self, o: Rc<dyn Observer>); fn detach(&mut self, o: &Rc<dyn Observer>); fn notify(&self); }
struct Light { state: Signal, watchers: Vec<Rc<dyn Observer>>, history: VecDeque<Signal> }
struct Car { id: u32, moving: RefCell<bool>, log: Rc<RefCell<Vec<String>>> }
struct Camera { shots: RefCell<Vec<Signal>> }
impl Observer for Car { fn update(&self, s: Signal) { let go = matches!(s, Signal::Green); if *self.moving.borrow() != go { *self.moving.borrow_mut() = go; self.log.borrow_mut().push(format!("car {} {}", self.id, if go { "goes" } else { "stops" })); } } }
impl Observer for Camera { fn update(&self, s: Signal) { if s == Signal::Red { self.shots.borrow_mut().push(s); } } }
impl Subject for Light { fn attach(&mut self, o: Rc<dyn Observer>) { self.watchers.push(o); } fn detach(&mut self, o: &Rc<dyn Observer>) { self.watchers.retain(|w| !Rc::ptr_eq(w, o)); } fn notify(&self) { for w in self.watchers.iter() { w.update(self.state); } } }
impl Light { fn next(&mut self) { self.history.push_back(self.state); if self.history.len() > 3 { self.history.pop_front(); } self.state = match self.state { Signal::Red => Signal::Green, Signal::Green => Signal::Yellow, Signal::Yellow => Signal::Red }; self.notify(); } }
fn main() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let cars: Vec<Rc<Car>> = (1..=2).map(|id| Rc::new(Car { id, moving: RefCell::new(false), log: Rc::clone(&log) })).collect();
    let cam = Rc::new(Camera { shots: RefCell::new(vec![]) });
    let mut light = Light { state: Signal::Red, watchers: vec![], history: VecDeque::new() };
    for c in &cars { light.attach(c.clone()); }
    light.attach(cam.clone() as Rc<dyn Observer>);
    light.next(); light.next();
    let first: Rc<dyn Observer> = cars[0].clone(); light.detach(&first);
    println!("{} {}", light.watchers.len(), Rc::strong_count(&cars[0]));
    for _ in 0..3 { light.next(); }
    println!("{:?} {:?}", light.state, light.history); println!("{}", log.borrow().join(", ")); println!("{:?} {}", cam.shots.borrow(), cars.iter().filter(|c| *c.moving.borrow()).count());
}