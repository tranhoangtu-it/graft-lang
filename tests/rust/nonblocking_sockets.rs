use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;
use std::fmt::Write as FmtWrite;

fn serve_one(stream: &mut TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 16];
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        stream.write_all(&buf[..n])?;
    }
}

fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let addr = listener.local_addr()?;
    match listener.accept() {
        Ok(_) => println!("accepted"),
        Err(ref e) if e.kind() == ErrorKind::WouldBlock => println!("nobody yet"),
        Err(e) => println!("error {e}"),
    }
    let mut client = TcpStream::connect(&addr)?;
    client.write_all(b"echo me please, this is longer than the buffer")?;
    client.shutdown(std::net::Shutdown::Write)?;
    for stream in listener.incoming() {
        match stream {
            Ok(mut s) => {
                serve_one(&mut s)?;
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    let mut got = Vec::new();
    client.read_to_end(&mut got)?;
    println!("{}", String::from_utf8_lossy(&got));
    let mut out = std::io::stdout();
    writeln!(out, "done {}", got.len())?;
    let mut text = String::new();
    writeln!(text, "a={}", 1).unwrap();
    print!("{text}");
    std::io::stdout().flush().unwrap();
    let sockets = vec![TcpStream::connect(addr)?, TcpStream::connect(addr)?];
    println!("{}", sockets.len());
    let r = TcpStream::connect("127.0.0.1:1");
    if let Err(e) = r {
        if e.kind() == ErrorKind::ConnectionRefused {
            println!("refused");
        }
    }
    Ok(())
}


