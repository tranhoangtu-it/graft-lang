// Generic traits as objects: a message bus and middleware
use std::collections::HashMap;
use std::rc::Rc;

trait Handler<E> {
    fn handle(&mut self, event: &E) -> Option<E>;
    fn seen(&self) -> usize;
}
#[derive(Debug, Clone)]
struct Order { id: u32, total: f64, tags: Vec<String> }

struct Discount { over: f64, rate: f64, hits: usize }
struct Tagger { tag: String, hits: usize }
struct Filter<F: Fn(&Order) -> bool> { keep: F, hits: usize }

impl Handler<Order> for Discount {
    fn handle(&mut self, o: &Order) -> Option<Order> {
        self.hits += 1;
        if o.total > self.over { Some(Order { total: o.total * (1.0 - self.rate), ..o.clone() }) } else { Some(o.clone()) }
    }
    fn seen(&self) -> usize { self.hits }
}
impl Handler<Order> for Tagger {
    fn handle(&mut self, o: &Order) -> Option<Order> {
        self.hits += 1;
        let mut next = o.clone();
        next.tags.push(self.tag.clone());
        Some(next)
    }
    fn seen(&self) -> usize { self.hits }
}
struct Reject { below: f64, hits: usize }
impl Handler<Order> for Reject {
    fn handle(&mut self, o: &Order) -> Option<Order> { self.hits += 1; if o.total < self.below { None } else { Some(o.clone()) } }
    fn seen(&self) -> usize { self.hits }
}
struct Counter { n: usize }
impl Handler<i32> for Counter {
    fn handle(&mut self, e: &i32) -> Option<i32> { self.n += 1; if *e % 2 == 0 { Some(*e / 2) } else { None } }
    fn seen(&self) -> usize { self.n }
}

struct Chain<E> { steps: Vec<Box<dyn Handler<E>>> }
impl<E: Clone> Chain<E> {
    fn new() -> Self { Chain { steps: Vec::new() } }
    fn with(mut self, step: Box<dyn Handler<E>>) -> Self { self.steps.push(step); self }
    fn run(&mut self, event: E) -> Option<E> {
        let mut current = event;
        for step in self.steps.iter_mut() {
            current = step.handle(&current)?;
        }
        Some(current)
    }
    fn counts(&self) -> Vec<usize> { self.steps.iter().map(|s| s.seen()).collect() }
}

trait Greeter { fn greet(&self, who: &str) -> String; }
struct Polite;
struct Short { word: String }
impl Greeter for Polite { fn greet(&self, who: &str) -> String { format!("Good day, {}.", who) } }
impl Greeter for Short { fn greet(&self, who: &str) -> String { format!("{} {}", self.word, who) } }

struct Room { greeter: Rc<dyn Greeter>, people: Vec<String> }
impl Room { fn open(&self) -> Vec<String> { self.people.iter().map(|p| self.greeter.greet(p)).collect() } }

fn pick(polite: bool) -> Rc<dyn Greeter> { if polite { Rc::new(Polite) } else { Rc::new(Short { word: "yo".to_string() }) } }
fn maybe_greet(g: Option<&dyn Greeter>) -> String { match g { Some(g) => g.greet("you"), None => "...".to_string() } }

fn main() {
    let mut chain = Chain::new()
        .with(Box::new(Discount { over: 100.0, rate: 0.1, hits: 0 }))
        .with(Box::new(Reject { below: 20.0, hits: 0 }))
        .with(Box::new(Tagger { tag: "checked".to_string(), hits: 0 }));
    for (id, total) in [(1, 250.0), (2, 10.0), (3, 60.0)] {
        match chain.run(Order { id, total, tags: vec![] }) {
            Some(o) => println!("{:?}", o),
            None => println!("order {} rejected", id),
        }
    }
    println!("{:?}", chain.counts());
    let mut numbers: Chain<i32> = Chain::new();
    numbers = numbers.with(Box::new(Counter { n: 0 })).with(Box::new(Counter { n: 10 }));
    println!("{:?} {:?} {:?}", numbers.run(12), numbers.run(6), numbers.run(3));
    println!("{:?}", numbers.counts());
    let shared = pick(false);
    let rooms = vec![
        Room { greeter: Rc::clone(&shared), people: vec!["ann".to_string(), "bo".to_string()] },
        Room { greeter: shared.clone(), people: vec![] },
        Room { greeter: pick(true), people: vec!["cy".to_string()] },
    ];
    for r in &rooms { println!("{:?}", r.open()); }
    println!("{}", maybe_greet(Some(&Polite)));
    println!("{}", maybe_greet(Some(shared.as_ref())));
    println!("{}", maybe_greet(None));
    let mut by_lang: HashMap<&str, Rc<dyn Greeter>> = HashMap::new();
    by_lang.insert("en", Rc::new(Polite));
    by_lang.insert("sk", Rc::new(Short { word: "ahoj".into() }));
    println!("{}", by_lang["sk"].greet("ty"));
    println!("{}", by_lang.get("en").map(|g| g.greet("x")).unwrap_or_else(|| "?".to_string()));
}
