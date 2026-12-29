// Event handlers with a dispatcher
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
enum Event {
    KeyPress { key: char, shift: bool },
    Click(i32, i32),
    Tick,
    Quit,
}

trait EventHandler {
    fn handle(&mut self, event: &Event) -> bool;
    fn name(&self) -> &str;
    fn summary(&self) -> String {
        format!("handler {}", self.name())
    }
}

struct KeyLogger {
    keys: Vec<char>,
}

impl EventHandler for KeyLogger {
    fn handle(&mut self, event: &Event) -> bool {
        if let Event::KeyPress { key, shift } = event {
            let k = if *shift { key.to_ascii_uppercase() } else { *key };
            self.keys.push(k);
            return true;
        }
        false
    }
    fn name(&self) -> &str {
        "keys"
    }
    fn summary(&self) -> String {
        let text: String = self.keys.iter().collect();
        format!("typed {:?}", text)
    }
}

#[derive(Default)]
struct ClickCounter {
    clicks: u32,
    last: Option<(i32, i32)>,
}

impl EventHandler for ClickCounter {
    fn handle(&mut self, event: &Event) -> bool {
        match event {
            Event::Click(x, y) if *x >= 0 && *y >= 0 => {
                self.clicks += 1;
                self.last = Some((*x, *y));
                true
            }
            _ => false,
        }
    }
    fn name(&self) -> &str {
        "clicks"
    }
}

struct Ticker {
    label: String,
    left: usize,
}

impl EventHandler for Ticker {
    fn handle(&mut self, event: &Event) -> bool {
        if *event == Event::Tick && self.left > 0 {
            self.left -= 1;
            println!("{}: {} left", self.label, self.left);
            true
        } else {
            false
        }
    }
    fn name(&self) -> &str {
        &self.label
    }
}

struct Dispatcher {
    handlers: Vec<Box<dyn EventHandler>>,
    counts: HashMap<String, usize>,
    unhandled: Vec<Event>,
}

impl Dispatcher {
    fn new() -> Self {
        Dispatcher { handlers: Vec::new(), counts: HashMap::new(), unhandled: vec![] }
    }

    fn register(&mut self, handler: Box<dyn EventHandler>) {
        println!("registered {}", handler.name());
        self.handlers.push(handler);
    }

    fn dispatch(&mut self, event: Event) {
        let mut handled = false;
        for handler in self.handlers.iter_mut() {
            if handler.handle(&event) {
                handled = true;
                *self.counts.entry(handler.name().to_string()).or_insert(0) += 1;
            }
        }
        if !handled {
            self.unhandled.push(event);
        }
    }
}

fn main() {
    let mut dispatcher = Dispatcher::new();
    dispatcher.register(Box::new(KeyLogger { keys: Vec::new() }));
    dispatcher.register(Box::new(ClickCounter::default()));
    dispatcher.register(Box::new(Ticker { label: String::from("timer"), left: 2 }));

    let events = vec![
        Event::KeyPress { key: 'h', shift: true },
        Event::KeyPress { key: 'i', shift: false },
        Event::Click(10, 20),
        Event::Click(-1, 5),
        Event::Tick,
        Event::Tick,
        Event::Tick,
        Event::Quit,
    ];
    for event in events {
        dispatcher.dispatch(event);
    }

    for h in &dispatcher.handlers {
        println!("{}", h.summary());
    }
    let mut names: Vec<(&String, &usize)> = dispatcher.counts.iter().collect();
    names.sort();
    for (name, count) in names {
        println!("{name}: {count}");
    }
    println!("unhandled: {:?}", dispatcher.unhandled);
}
