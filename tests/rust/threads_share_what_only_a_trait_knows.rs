use std::sync::{Arc, Mutex}; use std::thread;
trait Job: Send + Sync { fn run(&self) -> u64; }
struct Sum { upto: u64, done: Mutex<u32> }
impl Job for Sum { fn run(&self) -> u64 { *self.done.lock().unwrap() += 1; (1..=self.upto).sum() } }
struct Fixed;
impl Job for Fixed { fn run(&self) -> u64 { 7 } }
fn main() {
    let s = Arc::new(Sum { upto: 100, done: Mutex::new(0) });
    let jobs: Vec<Arc<dyn Job>> = vec![s.clone(), Arc::new(Fixed), s.clone(), s.clone()];
    let mut hs = vec![];
    for j in &jobs { let j = Arc::clone(j); hs.push(thread::spawn(move || j.run())); }
    let all: Vec<u64> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    println!("{:?} {} {}", all, s.done.lock().unwrap(), Arc::strong_count(&s));
    drop(jobs);
    println!("{}", Arc::strong_count(&s));
}