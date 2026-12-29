use std::sync::mpsc;
use std::thread;
use std::time::Duration;

fn main() {
    let (tx, rx) = mpsc::channel();
    let tx1 = tx.clone();
    let a = thread::spawn(move || {
        let vals = vec![String::from("hi"), String::from("from"), String::from("the"), String::from("thread")];
        for val in vals {
            tx1.send(val).unwrap();
            thread::sleep(Duration::from_millis(2));
        }
    });
    a.join().unwrap();
    thread::spawn(move || {
        for val in ["more", "messages", "for", "you"] {
            tx.send(val.to_string()).unwrap();
        }
    });
    for received in rx {
        println!("Got: {}", received);
    }
}
