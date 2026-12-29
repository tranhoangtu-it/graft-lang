use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

fn handle(mut stream: TcpStream, count: Arc<Mutex<usize>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap() > 0 {
        *count.lock().unwrap() += 1;
        stream.write_all(format!("<{}>\n", line.trim()).as_bytes()).unwrap();
        line.clear();
    }
}

fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let count = Arc::new(Mutex::new(0));
    let server = {
        let count = count.clone();
        thread::spawn(move || {
            let mut all = Vec::new();
            for stream in listener.incoming().take(8) {
                let stream = stream.unwrap();
                let count = Arc::clone(&count);
                all.push(thread::spawn(move || handle(stream, count)));
            }
            for t in all { t.join().unwrap(); }
        })
    };
    let clients: Vec<_> = (0..8).map(|id| thread::spawn(move || {
        let mut s = TcpStream::connect(addr).unwrap();
        let mut reader = BufReader::new(s.try_clone().unwrap());
        let mut ok = 0;
        for k in 0..200 {
            let text = format!("{id}-{k}");
            s.write_all(format!("{text}\n").as_bytes()).unwrap();
            let mut back = String::new();
            reader.read_line(&mut back).unwrap();
            if back == format!("<{text}>\n") { ok += 1; }
        }
        s.shutdown(std::net::Shutdown::Write).unwrap();
        ok
    })).collect();
    let ok: i32 = clients.into_iter().map(|c| c.join().unwrap()).sum();
    server.join().unwrap();
    println!("{} {}", ok, count.lock().unwrap());
}
