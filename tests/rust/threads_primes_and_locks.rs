use std::sync::{Arc, Mutex, RwLock};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, AtomicU8, Ordering};
use std::thread;

fn is_prime(n: u64) -> bool { n >= 2 && (2..n).all(|d| n % d != 0) }

fn merge_sort(v: &mut Vec<i32>, depth: u32) {
    if v.len() < 2 { return; }
    let mut right = v.split_off(v.len() / 2);
    if depth > 0 {
        thread::scope(|s| {
            s.spawn(|| merge_sort(v, depth - 1));
            merge_sort(&mut right, depth - 1);
        });
    } else {
        merge_sort(v, 0);
        merge_sort(&mut right, 0);
    }
    let left = std::mem::take(v);
    let (mut i, mut j) = (0, 0);
    while i < left.len() && j < right.len() {
        if left[i] <= right[j] { v.push(left[i]); i += 1; } else { v.push(right[j]); j += 1; }
    }
    v.extend_from_slice(&left[i..]);
    v.extend_from_slice(&right[j..]);
}

struct Config { name: String, level: u8 }

fn main() {
    let next = Arc::new(AtomicU64::new(0));
    let found = Arc::new(Mutex::new(Vec::new()));
    let threads: Vec<_> = (0..4).map(|_| {
        let next = Arc::clone(&next);
        let found = Arc::clone(&found);
        thread::spawn(move || {
            loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                if n > 200 { break; }
                if is_prime(n) { found.lock().unwrap().push(n); }
            }
        })
    }).collect();
    for t in threads { t.join().expect("a thread failed"); }
    let mut primes = found.lock().unwrap().clone();
    primes.sort();
    println!("{} {:?}", primes.len(), &primes[primes.len() - 3..]);

    let mut v: Vec<i32> = (0..500).map(|x| (x * 7919) % 1009).collect();
    let mut w = v.clone();
    merge_sort(&mut v, 3);
    w.sort();
    println!("{} {:?}", v == w, &v[..5]);

    let config = Arc::new(RwLock::new(Config { name: "start".into(), level: 1 }));
    let changed = Arc::new(AtomicBool::new(false));
    let writer = {
        let (config, changed) = (config.clone(), changed.clone());
        thread::spawn(move || {
            let mut c = config.write().unwrap();
            c.name.push_str("ed");
            c.level += 1;
            changed.store(true, Ordering::Release);
        })
    };
    writer.join().unwrap();
    let c = config.read().unwrap();
    println!("{} {} {}", c.name, c.level, changed.load(Ordering::Acquire));

    let small = AtomicU8::new(250);
    println!("{} {}", small.fetch_add(10, Ordering::SeqCst), small.load(Ordering::SeqCst));
    let n = AtomicUsize::new(3);
    println!("{} {}", n.fetch_sub(4, Ordering::SeqCst), n.load(Ordering::SeqCst));
    println!("{} {}", n.fetch_max(5, Ordering::SeqCst), n.fetch_min(2, Ordering::SeqCst));
    println!("{:?} {:?}", n, n.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |x| if x < 10 { Some(x + 1) } else { None }));
    println!("{:?}", n.compare_exchange(3, 30, Ordering::SeqCst, Ordering::Relaxed));
    let m = Mutex::new(vec![1, 2]);
    println!("{:?} {:?}", m, m.try_lock().is_ok());
    let held = m.lock().unwrap();
    println!("{}", m.try_lock().is_err());
    drop(held);
    println!("{}", m.try_lock().is_ok());
    let results: Vec<Result<i32, String>> = (0..3).map(|i| thread::spawn(move || if i == 1 { Err(format!("bad {i}")) } else { Ok(i) }).join().unwrap()).collect();
    println!("{:?}", results);
}
