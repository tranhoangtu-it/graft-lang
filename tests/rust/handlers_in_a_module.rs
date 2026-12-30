use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

mod events {
    #[derive(Debug, Clone, PartialEq)]
    pub enum Event {
        Click { x: i32, y: i32 },
        Key(char),
        Quit,
    }

    pub type Handler = Box<dyn FnMut(&Event) -> bool>;

    #[derive(Default)]
    pub struct Bus {
        handlers: Vec<(String, Handler)>,
    }

    impl Bus {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn on(&mut self, name: &str, handler: Handler) {
            self.handlers.push((name.to_string(), handler));
        }

        pub fn send(&mut self, event: Event) -> Vec<String> {
            let mut used = Vec::new();
            for (name, handler) in self.handlers.iter_mut() {
                if handler(&event) {
                    used.push(name.clone());
                }
            }
            used
        }
    }
}

use events::{Bus, Event};

fn main() {
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let counts = Rc::new(RefCell::new(BTreeMap::new()));
    let mut bus = Bus::new();
    {
        let log = Rc::clone(&log);
        bus.on(
            "logger",
            Box::new(move |e| {
                log.borrow_mut().push(format!("{:?}", e));
                true
            }),
        );
    }
    {
        let counts = Rc::clone(&counts);
        bus.on(
            "keys",
            Box::new(move |e| match e {
                Event::Key(c) => {
                    *counts.borrow_mut().entry(*c).or_insert(0) += 1;
                    true
                }
                _ => false,
            }),
        );
    }
    for e in [
        Event::Key('a'),
        Event::Click { x: 1, y: -2 },
        Event::Key('b'),
        Event::Key('a'),
        Event::Quit,
    ] {
        println!("{:?}", bus.send(e));
    }
    println!("{}", log.borrow().join("; "));
    println!("{:?}", counts.borrow());
}
