use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, RwLock};
use std::thread;

#[derive(Default)]
struct Shared {
    data: RwLock<HashMap<String, String>>,
}

fn handle(stream: TcpStream, shared: Arc<Shared>) -> std::io::Result<()> {
    let mut writer = stream.try_clone()?;
    let reader = BufReader::new(stream);
    for line in reader.lines() {
        let line = line?;
        let parts: Vec<&str> = line.split_whitespace().collect();
        let reply = match parts.as_slice() {
            ["SET", key, value] => {
                shared.data.write().unwrap().insert(key.to_string(), value.to_string());
                "OK".to_string()
            }
            ["GET", key] => match shared.data.read().unwrap().get(*key) {
                Some(v) => format!("VALUE {v}"),
                None => "NONE".to_string(),
            },
            ["COUNT"] => format!("{}", shared.data.read().unwrap().len()),
            ["QUIT"] => break,
            [] => continue,
            [other, ..] => format!("ERROR unknown command {other}"),
        };
        writeln!(writer, "{reply}")?;
    }
    Ok(())
}

fn ask(addr: std::net::SocketAddr, lines: &[&str]) -> std::io::Result<Vec<String>> {
    let mut stream = TcpStream::connect(addr)?;
    for l in lines {
        stream.write_all(l.as_bytes())?;
        stream.write_all(b"\n")?;
    }
    stream.write_all(b"QUIT\n")?;
    BufReader::new(stream).lines().collect()
}

fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    let shared = Arc::new(Shared::default());
    let server = {
        let shared = Arc::clone(&shared);
        thread::spawn(move || {
            let mut handlers = Vec::new();
            for stream in listener.incoming().take(5) {
                let shared = Arc::clone(&shared);
                match stream {
                    Ok(stream) => handlers.push(thread::spawn(move || handle(stream, shared))),
                    Err(e) => eprintln!("accept failed: {e}"),
                }
            }
            for h in handlers {
                h.join().unwrap().unwrap();
            }
        })
    };
    println!("{:?}", ask(addr, &["SET a 1", "GET a", "GET b", "HELLO x y", ""])?);
    let clients: Vec<_> = (0..3)
        .map(|i| thread::spawn(move || ask(addr, &[&format!("SET k{i} v{i}"), &format!("GET k{i}")])))
        .collect();
    for c in clients {
        println!("{:?}", c.join().unwrap()?);
    }
    println!("{:?}", ask(addr, &["COUNT"])?);
    server.join().unwrap();
    let mut keys: Vec<_> = shared.data.read().unwrap().keys().cloned().collect();
    keys.sort();
    println!("{keys:?}");
    Ok(())
}
