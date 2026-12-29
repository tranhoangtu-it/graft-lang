use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Departure { teller: usize },
    Arrival { customer: usize },
}

#[derive(Debug, PartialEq, Eq)]
struct Event {
    time: u64,
    kind: Kind,
}

impl Ord for Event {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reversed so that BinaryHeap yields the earliest event first.
        other.time.cmp(&self.time).then_with(|| match (&other.kind, &self.kind) {
            (Kind::Departure { teller: a }, Kind::Departure { teller: b }) => a.cmp(b),
            (Kind::Arrival { customer: a }, Kind::Arrival { customer: b }) => a.cmp(b),
            (Kind::Departure { .. }, _) => Ordering::Less,
            (Kind::Arrival { .. }, _) => Ordering::Greater,
        })
    }
}

impl PartialOrd for Event {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

fn simulate(tellers: usize, customers: usize, seed: u64) -> (u64, u64, usize) {
    let mut rng = Lcg(seed);
    let mut queue = BinaryHeap::new();
    let mut arrivals = Vec::with_capacity(customers);
    let mut clock = 0;
    for customer in 0..customers {
        clock += rng.below(4);
        arrivals.push(clock);
        queue.push(Event { time: clock, kind: Kind::Arrival { customer } });
    }

    let mut idle: Vec<usize> = (0..tellers).rev().collect();
    let mut line: VecDeque<usize> = VecDeque::new();
    let (mut total_wait, mut longest_line, mut end) = (0, 0, 0);
    while let Some(Event { time, kind }) = queue.pop() {
        end = time;
        match kind {
            Kind::Arrival { customer } => line.push_back(customer),
            Kind::Departure { teller } => idle.push(teller),
        }
        while !line.is_empty() {
            let Some(teller) = idle.pop() else { break };
            let customer = line.pop_front().expect("line is not empty");
            total_wait += time - arrivals[customer];
            let service = 2 + rng.below(7);
            queue.push(Event { time: time + service, kind: Kind::Departure { teller } });
        }
        longest_line = longest_line.max(line.len());
    }
    (end, total_wait, longest_line)
}

fn main() {
    const CUSTOMERS: usize = 200;
    println!("tellers  closing  avg wait  max line");
    for tellers in 1..=5 {
        let (end, wait, line) = simulate(tellers, CUSTOMERS, 0x5eed);
        let avg = wait as f64 / CUSTOMERS as f64;
        println!("{tellers:>7}  {end:>7}  {avg:>8.2}  {line:>8}");
    }
}
