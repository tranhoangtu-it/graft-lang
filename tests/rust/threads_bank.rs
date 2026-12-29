use std::sync::{Arc, Mutex, RwLock, Condvar, Barrier};
use std::sync::atomic::{AtomicUsize, AtomicBool, AtomicI64, Ordering};
use std::collections::HashMap;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
struct Account { name: String, balance: i64 }

struct Bank { accounts: Mutex<Vec<Account>>, transfers: AtomicUsize }

impl Bank {
    fn new() -> Self {
        Bank {
            accounts: Mutex::new(vec![
                Account { name: "a".to_string(), balance: 100 },
                Account { name: "b".to_string(), balance: 50 },
            ]),
            transfers: AtomicUsize::new(0),
        }
    }
    fn transfer(&self, from: usize, to: usize, amount: i64) -> Result<(), String> {
        let mut accounts = self.accounts.lock().unwrap();
        if accounts[from].balance < amount {
            return Err(format!("{} has only {}", accounts[from].name, accounts[from].balance));
        }
        accounts[from].balance -= amount;
        accounts[to].balance += amount;
        self.transfers.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn total(&self) -> i64 { self.accounts.lock().unwrap().iter().map(|a| a.balance).sum() }
}

fn main() {
    let bank = Arc::new(Bank::new());
    let handles: Vec<_> = (0..4).map(|i| {
        let bank = Arc::clone(&bank);
        thread::spawn(move || {
            for k in 0..50 {
                let _ = bank.transfer((i + k) % 2, (i + k + 1) % 2, 1);
            }
        })
    }).collect();
    for h in handles { h.join().unwrap(); }
    println!("{} {}", bank.total(), bank.transfers.load(Ordering::SeqCst));
    println!("{:?}", bank.transfer(0, 1, 1000));

    let cache: Arc<RwLock<HashMap<String, i32>>> = Arc::new(RwLock::new(HashMap::new()));
    {
        let mut w = cache.write().unwrap();
        w.insert("one".to_string(), 1);
        w.insert("two".to_string(), 2);
    }
    let readers: Vec<thread::JoinHandle<i32>> = (0..3).map(|_| {
        let cache = Arc::clone(&cache);
        thread::spawn(move || cache.read().unwrap().values().sum())
    }).collect();
    for r in readers { println!("sum {}", r.join().unwrap()); }
    if let Some(x) = cache.write().unwrap().get_mut("one") { *x += 10; }
    println!("{:?}", cache.read().unwrap().get("one"));

    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let pair2 = Arc::clone(&pair);
    let waiter = thread::spawn(move || {
        let (lock, cvar) = &*pair2;
        let mut ready = lock.lock().unwrap();
        while !*ready { ready = cvar.wait(ready).unwrap(); }
        println!("ready");
    });
    thread::sleep(Duration::from_millis(5));
    {
        let (lock, cvar) = &*pair;
        *lock.lock().unwrap() = true;
        cvar.notify_one();
    }
    waiter.join().unwrap();

    let stop = Arc::new(AtomicBool::new(false));
    let count = Arc::new(AtomicI64::new(0));
    let worker = {
        let stop = stop.clone();
        let count = count.clone();
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) { count.fetch_add(1, Ordering::Relaxed); }
        })
    };
    while count.load(Ordering::Relaxed) < 1000 { thread::yield_now(); }
    stop.store(true, Ordering::Relaxed);
    worker.join().unwrap();
    println!("{}", count.load(Ordering::SeqCst) >= 1000);
    let was = count.swap(5, Ordering::SeqCst);
    println!("{} {:?} {:?}", was >= 1000, count.compare_exchange(5, 6, Ordering::SeqCst, Ordering::SeqCst), count.compare_exchange(5, 7, Ordering::SeqCst, Ordering::SeqCst));

    let barrier = Arc::new(Barrier::new(3));
    let leaders = Arc::new(AtomicUsize::new(0));
    let hs: Vec<_> = (0..3).map(|_| {
        let (b, l) = (Arc::clone(&barrier), Arc::clone(&leaders));
        thread::spawn(move || { if b.wait().is_leader() { l.fetch_add(1, Ordering::SeqCst); } })
    }).collect();
    for h in hs { h.join().unwrap(); }
    println!("leaders {}", leaders.load(Ordering::SeqCst));
    let data = Arc::new(Mutex::new(vec![1, 2, 3]));
    data.lock().unwrap().push(4);
    let inner = Arc::try_unwrap(data).unwrap().into_inner().unwrap();
    println!("{:?} {}", inner, Arc::strong_count(&bank));
}
