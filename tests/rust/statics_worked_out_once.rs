use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, RwLock};
use std::thread;

struct Config {
    name: String,
    limit: u32,
}

static CONFIG: LazyLock<Config> = LazyLock::new(|| {
    println!("loading");
    Config {
        name: "main".to_string(),
        limit: 3,
    }
});
static PRIMES: LazyLock<Vec<u32>> = LazyLock::new(first_primes);
static CACHE: LazyLock<Mutex<HashMap<u64, u64>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static SHARED: OnceLock<Mutex<Vec<i32>>> = OnceLock::new();
static USERS: RwLock<Vec<String>> = RwLock::new(Vec::new());
static HITS: AtomicU64 = AtomicU64::new(0);

const fn square(x: u32) -> u32 {
    x * x
}
const SIDE: u32 = square(7);
static WORDS: [&str; 3] = ["a", "b", "c"];

fn first_primes() -> Vec<u32> {
    let mut v: Vec<u32> = Vec::new();
    let mut n = 2;
    while v.len() < 5 {
        if v.iter().all(|p| n % p != 0) {
            v.push(n);
        }
        n += 1;
    }
    v
}

fn shared() -> &'static Mutex<Vec<i32>> {
    SHARED.get_or_init(|| Mutex::new(vec![1]))
}

fn fib(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    if let Some(&v) = CACHE.lock().unwrap().get(&n) {
        HITS.fetch_add(1, Ordering::Relaxed);
        return v;
    }
    let v = fib(n - 1) + fib(n - 2);
    CACHE.lock().unwrap().insert(n, v);
    v
}

fn main() {
    println!("start");
    println!("{} {}", CONFIG.name, CONFIG.limit);
    println!("{}", CONFIG.limit + 1);
    println!("{:?} {}", *PRIMES, PRIMES.len());
    println!("{}", PRIMES.iter().sum::<u32>());
    println!("{} {}", fib(50), HITS.load(Ordering::Relaxed));
    println!("{:?}", SHARED.get().is_none());
    shared().lock().unwrap().push(2);
    println!("{:?}", shared().lock().unwrap());
    println!("{}", SHARED.set(Mutex::new(vec![])).is_err());
    let hs: Vec<_> = (0..3)
        .map(|i| {
            thread::spawn(move || {
                USERS.write().unwrap().push(format!("u{i}"));
                PRIMES[i]
            })
        })
        .collect();
    let sum: u32 = hs.into_iter().map(|h| h.join().unwrap()).sum();
    println!("{sum} {}", USERS.read().unwrap().len());
    println!("{} {:?}", SIDE, WORDS);
    let c = &CONFIG;
    println!("{}", c.name);
    let a = Arc::new(5);
    println!("{}", a);
    let once: OnceLock<i32> = OnceLock::new();
    println!("{:?} {}", once.get(), once.get_or_init(|| 4));
    println!("{:?} {:?}", once.get(), once.set(9));
}
