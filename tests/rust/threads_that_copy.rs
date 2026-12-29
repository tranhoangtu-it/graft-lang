use std::sync::mpsc;
use std::thread;
fn main() {
    let mut n = 0;
    thread::scope(|s| { s.spawn(move || { n += 1; println!("{n}"); }); });
    println!("{n}");
    let mut count = 0;
    let mut next = move || { count += 1; count };
    println!("{} {}", next(), next());
    let (tx, rx) = mpsc::channel::<u8>();
    let h = thread::spawn(move || rx.recv().unwrap().wrapping_add(10));
    tx.send(250).unwrap();
    println!("{}", h.join().unwrap());
    let (a, b) = mpsc::sync_channel::<i32>(3);
    println!("{}", b.try_recv().is_err());
    drop(a);
}
