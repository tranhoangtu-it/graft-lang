use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

trait Shape: Send + Sync {
    fn area(&self) -> f64;
    fn name(&self) -> String;
}
struct Square(f64);
struct Circle { r: f64, seen: Mutex<u32> }
impl Shape for Square {
    fn area(&self) -> f64 { self.0 * self.0 }
    fn name(&self) -> String { "square".to_string() }
}
impl Shape for Circle {
    fn area(&self) -> f64 { *self.seen.lock().unwrap() += 1; 3.0 * self.r * self.r }
    fn name(&self) -> String { format!("circle {}", self.seen.lock().unwrap()) }
}
trait Job: Send { fn run(&self) -> i64; }
struct Sum(Vec<i64>);
impl Job for Sum { fn run(&self) -> i64 { self.0.iter().sum() } }

fn main() {
    let one: Arc<dyn Shape> = Arc::new(Circle { r: 2.0, seen: Mutex::new(0) });
    let threads: Vec<_> = (0..4).map(|_| { let s = Arc::clone(&one); thread::spawn(move || s.area()) }).collect();
    let mut total = 0.0;
    for t in threads { total += t.join().unwrap(); }
    println!("{} {}", total, one.name());

    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Square(2.0)), Box::new(Circle { r: 1.0, seen: Mutex::new(0) })];
    let shapes = Arc::new(shapes);
    let handles: Vec<_> = (0..2).map(|i| { let shapes = shapes.clone(); thread::spawn(move || shapes[i].area()) }).collect();
    for h in handles { println!("{}", h.join().unwrap()); }

    let (tx, rx) = mpsc::channel::<Box<dyn Job>>();
    let worker = thread::spawn(move || { let mut n = 0; for job in rx { n += job.run(); } n });
    tx.send(Box::new(Sum(vec![1, 2, 3]))).unwrap();
    tx.send(Box::new(Sum(vec![10]))).unwrap();
    drop(tx);
    println!("{}", worker.join().unwrap());
    thread::sleep(Duration::from_millis(1));
    let (t2, r2) = mpsc::channel::<i32>();
    println!("{:?}", r2.recv_timeout(Duration::from_millis(5)));
    drop(t2);
    println!("{:?}", r2.recv_timeout(Duration::MAX));
}
