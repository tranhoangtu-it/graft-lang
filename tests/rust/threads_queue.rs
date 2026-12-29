use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

struct Queue<T> { items: Mutex<VecDeque<T>>, ready: Condvar, space: Condvar, limit: usize }

impl<T> Queue<T> {
    fn new(limit: usize) -> Self {
        Queue { items: Mutex::new(VecDeque::new()), ready: Condvar::new(), space: Condvar::new(), limit }
    }
    fn push(&self, x: T) {
        let mut items = self.items.lock().unwrap();
        while items.len() >= self.limit { items = self.space.wait(items).unwrap(); }
        items.push_back(x);
        self.ready.notify_one();
    }
    fn pop(&self) -> T {
        let mut items = self.ready.wait_while(self.items.lock().unwrap(), |q| q.is_empty()).unwrap();
        let x = items.pop_front().unwrap();
        self.space.notify_one();
        x
    }
}

fn count_words(texts: &[&str]) -> HashMap<String, usize> {
    let mut parts = Vec::new();
    for t in texts {
        let t = t.to_string();
        parts.push(thread::spawn(move || {
            let mut m: HashMap<String, usize> = HashMap::new();
            for w in t.split_whitespace() { *m.entry(w.to_lowercase()).or_insert(0) += 1; }
            m
        }));
    }
    let mut all = HashMap::new();
    for p in parts {
        for (w, n) in p.join().unwrap() { *all.entry(w).or_insert(0) += n; }
    }
    all
}

fn main() {
    let q = Arc::new(Queue::new(3));
    let producers: Vec<_> = (0..3).map(|p| {
        let q = Arc::clone(&q);
        thread::spawn(move || for i in 0..100 { q.push(p * 1000 + i); })
    }).collect();
    let consumers: Vec<_> = (0..2).map(|_| {
        let q = q.clone();
        thread::spawn(move || {
            let mut sum = 0i64;
            for _ in 0..150 { sum += q.pop(); }
            sum
        })
    }).collect();
    for p in producers { p.join().unwrap(); }
    let total: i64 = consumers.into_iter().map(|c| c.join().unwrap()).sum();
    println!("{total}");

    let words = count_words(&["the cat and the hat", "The dog and the cat", "a hat"]);
    let mut list: Vec<_> = words.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    println!("{:?}", list);

    let forks: Vec<Arc<Mutex<u32>>> = (0..5).map(|_| Arc::new(Mutex::new(0))).collect();
    let mut eaters = vec![];
    for i in 0..5 {
        let (a, b) = (i.min((i + 1) % 5), i.max((i + 1) % 5));
        let left = Arc::clone(&forks[a]);
        let right = Arc::clone(&forks[b]);
        eaters.push(thread::spawn(move || {
            for _ in 0..200 {
                let mut l = left.lock().unwrap();
                let mut r = right.lock().unwrap();
                *l += 1;
                *r += 1;
            }
        }));
    }
    for e in eaters { e.join().unwrap(); }
    println!("{:?}", forks.iter().map(|f| *f.lock().unwrap()).collect::<Vec<_>>());
}
