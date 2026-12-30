use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Click { x: i32, y: i32 },
    Key(char),
    Tick(u64),
}

trait EventHandler {
    fn handle(&mut self, event: &Event) -> bool;
    fn name(&self) -> String;
}

struct ClickCounter { clicks: usize, last: Option<(i32, i32)> }
struct KeyLogger { keys: String }

impl EventHandler for ClickCounter {
    fn handle(&mut self, event: &Event) -> bool {
        if let Event::Click { x, y } = event {
            self.clicks += 1;
            self.last = Some((*x, *y));
            return true;
        }
        false
    }
    fn name(&self) -> String { String::from("clicks") }
}

impl EventHandler for KeyLogger {
    fn handle(&mut self, event: &Event) -> bool {
        match event {
            Event::Key(c) => { self.keys.push(*c); true }
            _ => false,
        }
    }
    fn name(&self) -> String { "keys".to_owned() }
}

#[derive(Default)]
struct Dispatcher {
    handlers: Vec<Weak<RefCell<dyn EventHandler>>>,
    stats: HashMap<String, u32>,
}

impl Dispatcher {
    fn subscribe(&mut self, handler: Weak<RefCell<dyn EventHandler>>) { self.handlers.push(handler); }
    fn dispatch(&mut self, event: Event) -> usize {
        self.handlers.retain(|h| h.upgrade().is_some());
        let mut count = 0;
        for h in &self.handlers {
            if let Some(h) = h.upgrade() {
                if h.borrow_mut().handle(&event) {
                    count += 1;
                    *self.stats.entry(h.borrow().name()).or_insert(0) += 1;
                }
            }
        }
        count
    }
}

fn main() {
    let clicks = Rc::new(RefCell::new(ClickCounter { clicks: 0, last: None }));
    let keys = Rc::new(RefCell::new(KeyLogger { keys: String::new() }));
    let mut d = Dispatcher::default();
    let weak_clicks: Weak<RefCell<ClickCounter>> = Rc::downgrade(&clicks);
    d.subscribe(weak_clicks);
    let k: Rc<RefCell<dyn EventHandler>> = keys.clone();
    d.subscribe(Rc::downgrade(&k));
    let events = vec![Event::Click { x: 1, y: 2 }, Event::Key('a'), Event::Tick(5), Event::Key('b'), Event::Click { x: 3, y: 4 }];
    let handled: Vec<usize> = events.iter().cloned().map(|e| d.dispatch(e)).collect();
    println!("{:?}", handled);
    println!("{} {:?} {}", clicks.borrow().clicks, clicks.borrow().last, keys.borrow().keys);
    drop(k);
    drop(keys);
    println!("{} {}", d.dispatch(Event::Key('z')), d.handlers.len());
    let mut stats: Vec<_> = d.stats.iter().collect();
    stats.sort();
    println!("{:?}", stats);
}