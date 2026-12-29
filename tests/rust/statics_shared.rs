use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};
use std::thread;

static COUNTER: AtomicUsize = AtomicUsize::new(0);
static STOP: AtomicBool = AtomicBool::new(false);
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
static LIMITS: RwLock<i32> = RwLock::new(10);
static NAMES: OnceLock<HashMap<String, i32>> = OnceLock::new();
static GREETING: &str = "hi";

fn next_id() -> usize {
    COUNTER.fetch_add(1, Ordering::SeqCst)
}

fn names() -> &'static HashMap<String, i32> {
    NAMES.get_or_init(|| {
        let mut m = HashMap::new();
        m.insert("one".to_string(), 1);
        m
    })
}

fn main() {
    println!("{} {}", next_id(), next_id());
    let handles: Vec<_> = (0..4)
        .map(|i| {
            thread::spawn(move || {
                for _ in 0..100 {
                    next_id();
                }
                LOG.lock().unwrap().push(format!("worker {i}"));
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    println!("{}", COUNTER.load(Ordering::SeqCst));
    let mut log = LOG.lock().unwrap();
    log.sort();
    println!("{:?}", *log);
    *LIMITS.write().unwrap() += 5;
    println!("{}", LIMITS.read().unwrap());
    STOP.store(true, Ordering::Relaxed);
    println!("{} {}", STOP.load(Ordering::Relaxed), GREETING);
    println!("{:?}", names().get("one"));
}
