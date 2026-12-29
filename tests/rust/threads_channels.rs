use std::sync::mpsc::{self, sync_channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

#[derive(Debug)]
enum Event { Number(i64), Text(String), Done }

fn numbers(limit: i64) -> Receiver<i64> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for n in 1..=limit {
            if tx.send(n).is_err() { break; }
        }
    });
    rx
}

fn squares(input: Receiver<i64>) -> Receiver<i64> {
    let (tx, rx) = sync_channel(2);
    thread::spawn(move || {
        for n in input { if tx.send(n * n).is_err() { break; } }
    });
    rx
}

fn talk(tx: Sender<Event>, id: i64) {
    tx.send(Event::Number(id)).unwrap();
    tx.send(Event::Text(format!("from {id}"))).unwrap();
    tx.send(Event::Done).unwrap();
}

fn main() {
    let total: i64 = squares(numbers(100)).iter().sum();
    println!("{total}");
    let first: Vec<i64> = squares(numbers(1_000_000)).iter().take(5).collect();
    println!("{:?}", first);

    let (tx, rx) = mpsc::channel();
    for id in 0..3 {
        let tx = tx.clone();
        thread::spawn(move || talk(tx, id));
    }
    drop(tx);
    let mut sum = 0;
    let mut texts = Vec::new();
    let mut done = 0;
    while let Ok(event) = rx.recv() {
        match event {
            Event::Number(n) => sum += n,
            Event::Text(t) => texts.push(t),
            Event::Done => done += 1,
        }
    }
    texts.sort();
    println!("{sum} {done} {:?}", texts);

    let (tx, rx) = mpsc::channel::<i32>();
    match rx.try_recv() {
        Err(TryRecvError::Empty) => println!("empty"),
        other => println!("{:?}", other),
    }
    match rx.recv_timeout(Duration::from_millis(10)) {
        Err(RecvTimeoutError::Timeout) => println!("timeout"),
        other => println!("{:?}", other),
    }
    tx.send(7).unwrap();
    println!("{:?}", rx.recv_timeout(Duration::from_secs(5)));
    drop(tx);
    println!("{:?} {:?}", rx.try_recv(), rx.recv());
    if let Err(e) = rx.recv() { println!("{e}"); }
    if let Err(e) = rx.try_recv() { println!("{}", e); }

    let (tx, rx) = sync_channel::<String>(0);
    let h = thread::spawn(move || {
        for i in 0..3 { tx.send(format!("item {i}")).unwrap(); }
        "sender done"
    });
    for s in &rx { println!("{s}"); }
    println!("{}", h.join().unwrap());

    let (tx, rx) = mpsc::channel();
    drop(rx);
    println!("{}", tx.send(5).is_err());
    if let Err(e) = tx.send(6) { println!("{} {}", e, e.0); }
    let (tx, rx) = sync_channel(1);
    tx.send(1).unwrap();
    println!("{:?}", tx.try_send(2).is_err());
    println!("{:?}", rx.try_iter().collect::<Vec<i32>>());
}
