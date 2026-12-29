use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

fn handle(mut stream: TcpStream) {
    let buf_reader = BufReader::new(&stream);
    let request: Vec<_> = buf_reader
        .lines()
        .map(|result| result.unwrap())
        .take_while(|line| !line.is_empty())
        .collect();
    println!("request {:?}", request);
    let status = "HTTP/1.1 200 OK";
    let body = "hi";
    let response = format!("{status}\r\nContent-Length: {}\r\n\r\n{body}", body.len());
    stream.write_all(response.as_bytes()).unwrap();
    stream.flush().unwrap();
}

fn read_lines(address: &str) -> std::io::Result<()> {
    let listener = TcpListener::bind(address)?;
    let addr = listener.local_addr()?;
    let mut client = TcpStream::connect(addr)?;
    client.write_all(b"one\r\ntwo\nthree")?;
    writeln!(client, " and {}", 4)?;
    write!(client, "tail")?;
    client.shutdown(Shutdown::Write)?;
    let (stream, _) = listener.accept()?;
    let reader = BufReader::new(stream);
    for line in reader.lines() {
        let line = line?;
        println!("line [{}]", line);
    }
    Ok(())
}

fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    client.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    for stream in listener.incoming().take(1) {
        let stream = stream.unwrap();
        handle(stream);
    }
    let mut answer = String::new();
    client.read_to_string(&mut answer).unwrap();
    println!("{:?}", answer);

    read_lines("localhost:0").unwrap();

    let mut reader_side = TcpStream::connect(format!("127.0.0.1:{}", port)).unwrap();
    let (server, _) = listener.accept().unwrap();
    server.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    let mut reader = BufReader::new(server.try_clone().unwrap());
    let mut writer = server;
    writer.write_all("ping\n".as_bytes()).unwrap();
    let mut line = String::new();
    let mut client_reader = BufReader::new(&reader_side);
    let n = client_reader.read_line(&mut line).unwrap();
    println!("{n} {:?}", line);
    let mut buf = [0; 64];
    match reader.read(&mut buf) {
        Ok(n) => println!("read {n}"),
        Err(_) => println!("no data in time"),
    }
    reader_side.write_all(b"pong\n").unwrap();
    let mut got = String::new();
    reader.read_line(&mut got).unwrap();
    println!("{}", got.trim());

    match TcpStream::connect("127.0.0.1:1") {
        Ok(_) => println!("connected"),
        Err(_) => println!("refused"),
    }
    match TcpListener::bind("not an address") {
        Ok(_) => println!("bound"),
        Err(_) => println!("bad address"),
    }

    let a = UdpSocket::bind("127.0.0.1:0").unwrap();
    let b = UdpSocket::bind("127.0.0.1:0").unwrap();
    let to = b.local_addr().unwrap();
    let sent = a.send_to(b"datagram", to).unwrap();
    let mut buf = [0u8; 32];
    let (n, from) = b.recv_from(&mut buf).unwrap();
    println!("{sent} {n} {} {}", String::from_utf8_lossy(&buf[..n]), from == a.local_addr().unwrap());
    a.connect(to).unwrap();
    a.send("again".as_bytes()).unwrap();
    let n = b.recv(&mut buf).unwrap();
    println!("{}", std::str::from_utf8(&buf[..n]).unwrap());
}
