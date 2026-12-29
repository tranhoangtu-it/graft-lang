use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

#[derive(Debug, PartialEq, Eq, Clone)]
struct Event {
    time: u64,
    priority: u8,
    name: String,
}

impl Ord for Event {
    fn cmp(&self, other: &Self) -> Ordering {
        other.time.cmp(&self.time)
            .then_with(|| self.priority.cmp(&other.priority))
            .then_with(|| other.name.cmp(&self.name))
    }
}

impl PartialOrd for Event {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
}

struct Simulation {
    now: u64,
    queue: BinaryHeap<Event>,
}

impl Simulation {
    fn schedule(&mut self, delay: u64, priority: u8, name: impl Into<String>) {
        self.queue.push(Event { time: self.now + delay, priority, name: name.into() });
    }
    fn run<F>(&mut self, mut handler: F) where F: FnMut(&Event) -> Option<(u64, String)> {
        while let Some(ev) = self.queue.pop() {
            self.now = ev.time;
            if let Some((delay, name)) = handler(&ev) {
                self.schedule(delay, 1, name);
            }
        }
    }
}

fn main() {
    let mut sim = Simulation { now: 0, queue: BinaryHeap::new() };
    sim.schedule(5, 1, "late");
    sim.schedule(1, 1, "early");
    sim.schedule(1, 9, String::from("urgent"));
    let mut n = 0;
    sim.run(|ev| {
        n += 1;
        println!("t={:>3} {:<8} p{}", ev.time, ev.name, ev.priority);
        if ev.name.starts_with("early") && n < 6 { Some((2, format!("{}+", ev.name))) } else { None }
    });
    println!("{} events, now {}", n, sim.now);
    let mut heap = BinaryHeap::new();
    for x in [5, 1, 8, 3] { heap.push(Reverse(x)); }
    if let Some(Reverse(least)) = heap.peek() { println!("least {}", least); }
    while let Some(Reverse(x)) = heap.pop() { print!("{} ", x); }
    println!();
    let mut pairs = BinaryHeap::from(vec![(2, 'b'), (9, 'z'), (2, 'a')]);
    pairs.push((3, 'q'));
    println!("{:?}", pairs.into_sorted_vec());
}
