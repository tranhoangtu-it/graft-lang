// Compare with rustc: when a value with a function `drop` goes away.
#![allow(unused)]
use std::thread;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn show(n: &Noisy) {
    println!("show {}", n.0);
}
fn thread_whole() {
    let a = Noisy("a");
    let h = thread::spawn(move || {
        show(&a);
        println!("in thread");
    });
    h.join().unwrap();
    let b = Noisy("b");
    let h = thread::spawn(move || {
        let b = b;
        println!("has {}", b.0);
    });
    h.join().unwrap();
    println!("end");
}

fn channel() {
    let (tx, rx) = mpsc::channel();
    let h = thread::spawn(move || {
        for name in ["1", "2"] {
            tx.send(Noisy(name)).unwrap();
        }
    });
    h.join().unwrap();
    for n in rx {
        println!("got {}", n.0);
    }
    println!("end");
}

fn arc_mutex() {
    let m = Arc::new(Mutex::new(vec![Noisy("m1")]));
    let m2 = Arc::clone(&m);
    thread::spawn(move || {
        m2.lock().unwrap().push(Noisy("m2"));
    })
    .join()
    .unwrap();
    println!("len {}", m.lock().unwrap().len());
    let taken = m.lock().unwrap().pop();
    println!("taken {}", taken.is_some());
    drop(m);
    println!("end");
}

fn plain_closures() {
    let a = Noisy("a");
    let mut count = 0;
    let mut add = |n: &Noisy| {
        count += n.0.len();
        println!("adding {} to {}", n.0, a.0);
    };
    add(&Noisy("tmp"));
    add(&a);
    println!("count {}", count);
    let k = 5;
    let f = move |x: i32| x + k;
    println!("{}", f(1));
}

fn main() {
    println!("-- thread whole");
    thread_whole();
    println!("-- channel");
    channel();
    println!("-- arc mutex");
    arc_mutex();
    println!("-- plain closures");
    plain_closures();
}
