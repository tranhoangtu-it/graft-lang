use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;

struct Counter { n: Mutex<i32>, names: RwLock<Vec<String>> }
impl Counter {
    fn count(&self) -> i32 { *self.n.lock().unwrap() }
    fn extend(&self, more: &[&str]) { let mut names = self.names.write().unwrap(); for m in more { names.push(m.to_string()); } }
    fn nth(&self, i: usize) -> String { self.names.read().unwrap()[i].clone() }
    fn step(&self) { *self.n.lock().unwrap() += 1; }
}
trait Bag { fn ok(&self) -> bool; }
impl Bag for Counter { fn ok(&self) -> bool { self.count() > 1 } }

fn main() {
    let c = Arc::new(Counter { n: Mutex::new(0), names: RwLock::new(vec![]) });
    let all: Vec<_> = (0..3).map(|_| { let c = c.clone(); thread::spawn(move || c.step()) }).collect();
    for t in all { t.join().unwrap(); }
    c.extend(&["a", "b"]);
    println!("{} {} {}", c.count(), c.nth(1), c.ok());

    let m = Mutex::new(vec![1]);
    let v = vec![1, 2];
    m.lock().unwrap().extend(v.iter().map(|x| x + 1));
    m.lock().unwrap().extend_from_slice(&[7, 8]);
    m.lock().unwrap().append(&mut vec![9]);
    m.lock().unwrap().sort_unstable();
    println!("{:?}", m.lock().unwrap()); println!("{}", m.lock().unwrap().iter().count());
    println!("{:?}", m.lock().unwrap().iter().nth(1)); println!("{:?}", m.lock().unwrap().contains(&8));
    let seen = Mutex::new(HashMap::new());
    seen.lock().unwrap().insert("k".to_string(), 1);
    *seen.lock().unwrap().entry("k".to_string()).or_insert(0) += 5;
    println!("{}", seen.lock().unwrap().contains_key("k")); println!("{:?}", seen.lock().unwrap().get("k"));
    seen.lock().unwrap().insert("z".to_string(), 2);
    println!("{}", seen.lock().unwrap().len());
    let words = Arc::new(Mutex::new(HashSet::new()));
    words.lock().unwrap().extend(["x", "y", "x"]);
    println!("{}", words.lock().unwrap().len());
    let q = Mutex::new(VecDeque::new());
    q.lock().unwrap().extend([1, 2, 3]);
    println!("{:?}", q.lock().unwrap().pop_front()); println!("{}", q.lock().unwrap().iter().sum::<i32>());
    let text = Arc::new(Mutex::new(String::new()));
    text.lock().unwrap().push_str("héllo");
    println!("{}", text.lock().unwrap().to_uppercase()); println!("{}", text.lock().unwrap().chars().count());
    let r = RwLock::new(vec![3, 1, 2]);
    println!("{}", r.read().unwrap().first().unwrap());
    r.write().unwrap().sort();
    println!("{:?}", *r.read().unwrap());
}
