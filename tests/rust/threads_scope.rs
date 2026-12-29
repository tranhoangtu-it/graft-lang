use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;
use std::thread;

fn main() {
    let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    let names = ["x".to_string(), "y".to_string()];
    let mut total = 0;
    let count = AtomicI32::new(0);
    let log = Mutex::new(Vec::new());
    thread::scope(|s| {
        for chunk in data.chunks(3) {
            let log = &log;
            let count = &count;
            s.spawn(move || {
                let sum: i32 = chunk.iter().sum();
                count.fetch_add(sum, Ordering::Relaxed);
                log.lock().unwrap().push(sum);
            });
        }
        s.spawn(|| {
            for x in &data { total += x; }
        });
    });
    let mut log = log.into_inner().unwrap();
    log.sort();
    println!("{} {} {:?}", total, count.load(Ordering::Relaxed), log);

    let parts: Vec<i32> = thread::scope(|s| {
        let handles: Vec<_> = data.chunks(4).map(|c| s.spawn(move || c.iter().map(|x| x * x).sum::<i32>())).collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("{:?}", parts);

    let mut grid = vec![vec![0; 4]; 3];
    thread::scope(|s| {
        for (i, row) in grid.iter_mut().enumerate() {
            s.spawn(move || {
                for (k, cell) in row.iter_mut().enumerate() { *cell = i * 10 + k; }
            });
        }
    });
    println!("{:?}", grid);

    let mut a = vec![3, 1, 2];
    let mut b = 5;
    let r = thread::scope(|s| {
        let h1 = s.spawn(|| { a.push(9); a.len() });
        let h2 = s.spawn(|| { b += 1; b });
        (h1.join().unwrap(), h2.join().unwrap(), names.len())
    });
    println!("{:?} {:?} {}", r, a, b);
}
