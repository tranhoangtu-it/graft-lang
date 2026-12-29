use std::sync::{mpsc, Arc, Mutex};
use std::thread;

type Job = Box<dyn FnOnce() + Send + 'static>;

enum Message { Run(Job), Stop }

struct Worker { id: usize, thread: Option<thread::JoinHandle<()>> }

impl Worker {
    fn new(id: usize, receiver: Arc<Mutex<mpsc::Receiver<Message>>>) -> Worker {
        let thread = thread::spawn(move || loop {
            let message = receiver.lock().unwrap().recv().unwrap();
            match message {
                Message::Run(job) => job(),
                Message::Stop => break,
            }
        });
        Worker { id, thread: Some(thread) }
    }
}

pub struct ThreadPool { workers: Vec<Worker>, sender: mpsc::Sender<Message> }

impl ThreadPool {
    pub fn new(size: usize) -> ThreadPool {
        assert!(size > 0);
        let (sender, receiver) = mpsc::channel();
        let receiver = Arc::new(Mutex::new(receiver));
        let mut workers = Vec::with_capacity(size);
        for id in 0..size {
            workers.push(Worker::new(id, Arc::clone(&receiver)));
        }
        ThreadPool { workers, sender }
    }
    pub fn execute<F>(&self, f: F) where F: FnOnce() + Send + 'static {
        let job = Box::new(f);
        self.sender.send(Message::Run(job)).unwrap();
    }
    fn finish(&mut self) {
        for _ in &self.workers { self.sender.send(Message::Stop).unwrap(); }
        for worker in &mut self.workers {
            if let Some(thread) = worker.thread.take() { thread.join().unwrap(); }
        }
    }
}

fn main() {
    let mut pool = ThreadPool::new(4);
    let results = Arc::new(Mutex::new(vec![0u64; 20]));
    for i in 0..20 {
        let results = Arc::clone(&results);
        pool.execute(move || {
            let r = (1..=i as u64).product();
            results.lock().unwrap()[i] = r;
        });
    }
    pool.finish();
    println!("{:?}", results.lock().unwrap());
    println!("{}", pool.workers.iter().map(|w| w.id).sum::<usize>());
}
