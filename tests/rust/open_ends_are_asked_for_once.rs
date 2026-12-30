// `drain(n..)`, `replace_range(n.., ..)` and `splice(n.., ..)` go up to the end, and what they are
// called on is worked out once: a lock is taken once, and a function is called once.
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, RwLock};

struct Shared {
    items: Mutex<Vec<u32>>,
    name: RwLock<String>,
}

impl Shared {
    fn after(&self, n: usize) -> Vec<u32> {
        self.items.lock().unwrap().drain(n..).collect()
    }
    fn cut(&self, n: usize) {
        self.name.write().unwrap().replace_range(n.., "..");
    }
}

struct Turns {
    now: Cell<usize>,
}

impl Turns {
    fn next(&self) -> usize {
        let i = self.now.get();
        self.now.set(i + 1);
        println!("turn {i}");
        i
    }
}

fn at(log: &mut Vec<String>, i: usize) -> usize {
    log.push(format!("at {i}"));
    i
}

fn main() {
    let shared = Arc::new(Shared { items: Mutex::new((1..=8).collect()), name: RwLock::new("a long name".into()) });
    println!("{:?} {:?}", shared.after(6), shared.items.lock().unwrap());
    println!("{:?} {:?}", shared.after(6), shared.items.lock().unwrap().len());
    shared.cut(6);
    println!("{}", shared.name.read().unwrap());

    let list = RefCell::new(vec!['a', 'b', 'c', 'd', 'e']);
    let end: String = list.borrow_mut().drain(3..).collect();
    println!("{end} {:?}", list.borrow());
    let old: Vec<char> = list.borrow_mut().splice(1.., ['x', 'y', 'z']).collect();
    println!("{old:?} {:?}", list.borrow());
    let most = list.borrow().len() - 1;
    list.borrow_mut().drain(most..);
    println!("{:?}", list.borrow());

    let turns = Turns { now: Cell::new(0) };
    let mut rows = vec![vec![1, 2, 3], vec![4, 5, 6], vec![7, 8, 9]];
    let first: Vec<i32> = rows[turns.next()].drain(1..).collect();
    let second: i32 = rows[turns.next()].drain(2..).sum();
    rows[turns.next()].drain(..);
    println!("{first:?} {second} {rows:?} {}", turns.now.get());

    let mut log = Vec::new();
    let mut texts = vec![String::from("one"), String::from("two")];
    texts[at(&mut log, 1)].replace_range(1.., "wenty");
    let gone: String = texts[at(&mut log, 0)].drain(2..).collect();
    println!("{texts:?} {gone} {log:?}");

    let mut queues = vec![VecDeque::from([1, 2, 3, 4])];
    queues[0].push_front(0);
    let tail: Vec<i32> = queues[at(&mut log, 0)].drain(3..).collect();
    println!("{tail:?} {queues:?} {}", log.len());
}
