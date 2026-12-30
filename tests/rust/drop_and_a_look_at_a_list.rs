// Functions that only look at the elements of a list leave them where they are, also when these
// have a function `drop`.
use std::collections::{BTreeMap, HashMap, VecDeque};

struct Conn {
    name: String,
    port: i64,
}

impl Drop for Conn {
    fn drop(&mut self) {
        println!("close {}", self.name);
    }
}

fn conn(name: &str, port: i64) -> Conn {
    println!("open {}", name);
    Conn {
        name: name.to_string(),
        port,
    }
}

struct Pool {
    conns: Vec<Conn>,
    by_name: BTreeMap<String, Conn>,
}

impl Pool {
    fn find(&self, name: &str) -> Option<&Conn> {
        self.conns.iter().find(|c| c.name == name)
    }

    fn at(&self, i: usize) -> Option<&Conn> {
        self.conns.get(i)
    }

    fn named(&self, name: &str) -> Option<&Conn> {
        self.by_name.get(name)
    }

    fn port_of(&self, name: &str) -> i64 {
        match self.find(name) {
            Some(c) => c.port,
            None => -1,
        }
    }
}

fn highest(conns: &[Conn]) -> Option<&Conn> {
    conns.iter().max_by_key(|c| c.port)
}

fn show_later(conns: &[Conn]) {
    for (i, c) in conns.iter().enumerate().skip(1) {
        println!("later {} {}", i, c.name);
    }
}

fn made() -> Vec<Conn> {
    vec![conn("x", 1), conn("y", 2)]
}

fn main() {
    let mut conns = vec![conn("a", 80), conn("b", 443), conn("c", 22), conn("d", 443)];
    if let Some(c) = conns.first() {
        println!("first {}", c.name);
    }
    if let Some(c) = conns.last() {
        println!("last {}", c.name);
    }
    match conns.get(9) {
        Some(c) => println!("{}", c.name),
        None => println!("no ninth"),
    }
    println!("{}", conns.get(2).map(|c| c.port).unwrap_or(0));
    println!("{}", conns.iter().find(|c| c.port == 22).unwrap().name);
    println!("{}", conns.iter().find(|c| c.port == 1).is_none());
    println!("{}", conns.iter().filter(|c| c.port == 443).count());
    for c in conns.iter().filter(|c| c.port > 50) {
        println!("open {}", c.name);
    }
    let names: Vec<String> = conns.iter().filter(|c| c.port > 50).map(|c| c.name.clone()).collect();
    println!("{:?}", names);
    for (i, c) in conns.iter().enumerate() {
        println!("{} {}", i, c.name);
    }
    let at = conns.iter().enumerate().find(|(_, c)| c.port == 22).map(|(i, _)| i);
    println!("{:?}", at);
    for c in conns.iter().rev() {
        println!("back {}", c.name);
    }
    println!("{}", conns.iter().rev().find(|c| c.port == 443).unwrap().name);
    println!("{}", conns.iter().max_by_key(|c| c.port).unwrap().name);
    if let Some(c) = conns.iter().min_by_key(|c| c.port) {
        println!("lowest {}", c.name);
    }
    if let Some(c) = highest(&conns) {
        println!("highest {}", c.name);
    }
    show_later(&conns);
    println!("{}", conns.iter().skip(1).map(|c| c.port).sum::<i64>());
    println!("{}", conns.iter().take(2).map(|c| c.port).sum::<i64>());
    println!("--");
    if let Some(c) = made().first() {
        println!("made {}", c.name);
    }
    for c in made().iter() {
        println!("made {}", c.name);
    }
    println!("--");
    let gone = conns.remove(1);
    println!("gone {}", gone.name);
    let mut by_name = BTreeMap::new();
    by_name.insert("e".to_string(), conn("e", 5));
    let pool = Pool { conns, by_name };
    if let Some(c) = pool.find("c") {
        println!("found {}", c.name);
    }
    if let Some(c) = pool.at(0) {
        println!("at {}", c.name);
    }
    if let Some(c) = pool.named("e") {
        println!("named {}", c.name);
    }
    println!("{} {}", pool.port_of("d"), pool.port_of("z"));
    let mut map: HashMap<i64, Conn> = HashMap::new();
    map.insert(1, conn("f", 6));
    println!("{}", map.get(&1).unwrap().name);
    println!("{}", map.get(&2).is_none());
    let mut queue = VecDeque::new();
    queue.push_back(conn("2", 2));
    queue.push_front(conn("1", 1));
    queue.push_back(conn("3", 3));
    println!("{} {}", queue.front().unwrap().name, queue.back().unwrap().name);
    println!("{}", queue.get(1).unwrap().name);
    println!("end");
}
