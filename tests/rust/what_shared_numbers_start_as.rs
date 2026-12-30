// Numbers that threads share, in a `static` and in other places, start as what is given for them.
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering::*};
use std::sync::Mutex;

const ROOM: usize = 4;
static NEXT: AtomicUsize = AtomicUsize::new(1);
static DONE: AtomicBool = AtomicBool::new(false);
static LEAST: AtomicI64 = AtomicI64::new(-3);
static SMALL: AtomicU8 = AtomicU8::new(250);
static LARGE: AtomicU64 = AtomicU64::new(u64::MAX);
static TWICE: AtomicUsize = AtomicUsize::new(ROOM * 2);
static ALL: Mutex<Vec<i32>> = Mutex::new(Vec::new());

struct Hits {
    count: AtomicU32,
}

fn main() {
    NEXT.fetch_add("2".parse().unwrap_or(1), SeqCst);
    DONE.store(true, SeqCst);
    SMALL.fetch_add(10, SeqCst);
    ALL.lock().unwrap().push(3);
    println!("{} {} {}", NEXT.load(SeqCst), DONE.load(SeqCst), LEAST.load(SeqCst));
    println!("{} {} {}", SMALL.load(SeqCst), LARGE.load(SeqCst), TWICE.load(SeqCst));
    println!("{:?}", ALL.lock().unwrap());
    let hits = Hits { count: AtomicU32::new(7) };
    hits.count.fetch_sub(8, SeqCst);
    println!("{}", hits.count.load(SeqCst));
    let read = AtomicI64::new("-5".parse().unwrap_or(0));
    println!("{read:?} {:?}", read.compare_exchange(-5, "300".parse().unwrap_or(1), SeqCst, SeqCst));
    println!("{}", read.load(SeqCst) + "7".parse().unwrap_or(0));
    let row: Vec<AtomicUsize> = (0..3).map(|_| AtomicUsize::new(0)).collect();
    row[1].store(5, Relaxed);
    println!("{row:?}");
}
