//! Servers and clients written in Graft, on 127.0.0.1: what they are sent here is what
//! browsers send, and what browsers never would. Every socket and every program has a time
//! limit, so that a server that hangs fails its test instead of the suite.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use common::{compile_for, linux, scratch_dir};
use graft::link::Os;

const PATIENCE: Duration = Duration::from_secs(20);

const SERVER: &str = r#"
fn route(req: &Request, folder: &string) -> Response uses io {
    match (clone(req.method), clone(req.path)) {
        ("GET", "/") => text("hello"),
        ("POST", "/echo") => text(clone(req.body)),
        ("GET", "/big") => text("x".repeat(1000000)),
        ("GET", "/query") => text("{req.query_param(\"a\"):?} {req.query_param(\"b\"):?}"),
        ("GET", "/header") => text("{req.header(\"x-test\"):?}"),
        ("GET", "/inject") => text("no").with_header("X-Bad", "a\r\nSet-Cookie: stolen=1"),
        ("GET", "/moved") => redirect("/"),
        ("PUT", _) => respond(201, "made {req.path}").with_header("X-Made", "yes"),
        ("GET", path) if path.starts_with("/files/") => {
            serve_file(folder, &path.slice(6, path.len()))
        }
        _ => not_found(),
    }
}

fn main() {
    let folder = clone(args()[0]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    print(listener.local_addr().unwrap().port());
    let mut limits = http_limits();
    if args().len() > 1 {
        limits.request_timeout_ms = 600;
        limits.idle_timeout_ms = 900;
        limits.write_timeout_ms = 900;
        limits.max_connections = 4;
    }
    serve_with(listener, limits, |req| route(&req, &folder));
}
"#;

/// A compiled program that runs beside the test, stopped when the test is over.
struct Running {
    child: Child,
    port: u16,
    folder: PathBuf,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn build(name: &str, src: &str) -> (PathBuf, PathBuf) {
    let folder = scratch_dir(name);
    let exe = folder.join(if cfg!(windows) { "p.exe" } else { "p" });
    let image = compile_for(Os::host(), src).unwrap_or_else(|d| panic!("{}", d[0].to_human()));
    std::fs::write(&exe, image).expect("write the program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    (folder, exe)
}

/// Starts a server, which says its port on its first line.
fn start(name: &str, src: &str, limited: bool) -> Running {
    let (folder, exe) = build(name, src);
    let served = folder.join("served");
    std::fs::create_dir_all(served.join("sub")).expect("folder");
    std::fs::write(served.join("a.txt"), "file a").expect("file");
    std::fs::write(served.join("sub").join("index.html"), "<p>index</p>").expect("file");
    std::fs::write(folder.join("secret.txt"), "secret").expect("file");
    std::fs::write(served.join(".env"), "secret").expect("file");
    std::fs::write(served.join("common.txt"), "not a device").expect("file");
    let mut command = Command::new(&exe);
    command.arg(&served);
    if limited {
        command.arg("limited");
    }
    command.stdout(Stdio::piped());
    let mut child = graft::runner::start(&mut command).expect("start the server");
    let stdout = child.stdout.take().expect("a pipe");
    let (tell, told) = mpsc::channel();
    thread::spawn(move || {
        let mut lines = BufReader::new(stdout);
        let mut line = String::new();
        let _ = lines.read_line(&mut line);
        let _ = tell.send(line);
        // What the server prints later must not stop it.
        let _ = std::io::copy(&mut lines, &mut std::io::sink());
    });
    let line = told
        .recv_timeout(PATIENCE)
        .expect("the server says its port");
    let port = line.trim().parse().expect("a port");
    Running {
        child,
        port,
        folder,
    }
}

impl Running {
    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect(("127.0.0.1", self.port)).expect("connect");
        stream.set_read_timeout(Some(PATIENCE)).expect("limit");
        stream.set_write_timeout(Some(PATIENCE)).expect("limit");
        stream
    }

    /// The answer to one request on a connection of its own.
    fn ask(&self, request: &[u8]) -> Answer {
        let mut stream = self.connect();
        stream.write_all(request).expect("send");
        Answers::new(stream).next()
    }

    fn get(&self, path: &str) -> Answer {
        self.ask(format!("GET {path} HTTP/1.1\r\nHost: t\r\n\r\n").as_bytes())
    }
}

#[derive(Debug)]
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        let found = self
            .headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name));
        found.map(|(_, v)| v.as_str())
    }
}

/// The answers on one connection, one after the other.
struct Answers {
    from: BufReader<TcpStream>,
}

impl Answers {
    fn new(stream: TcpStream) -> Answers {
        Answers {
            from: BufReader::new(stream),
        }
    }

    fn line(&mut self) -> String {
        let mut line = String::new();
        self.from.read_line(&mut line).expect("a line in time");
        line.trim_end().to_string()
    }

    fn head(&mut self) -> Answer {
        let first = self.line();
        assert!(first.starts_with("HTTP/1.1 "), "not an answer: `{first}`");
        let status = first[9..12].parse().expect("a status");
        let mut headers = Vec::new();
        loop {
            let line = self.line();
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(": ").expect("a header");
            headers.push((name.to_string(), value.to_string()));
        }
        Answer {
            status,
            headers,
            body: String::new(),
        }
    }

    fn next(&mut self) -> Answer {
        let mut answer = self.head();
        let length = answer.header("content-length").unwrap_or("0");
        let mut body = vec![0; length.parse().expect("a length")];
        self.from.read_exact(&mut body).expect("the body");
        answer.body = String::from_utf8_lossy(&body).into_owned();
        answer
    }

    /// Whether the server has closed the connection, with nothing more to say.
    fn is_over(&mut self) -> bool {
        let mut rest = [0; 1];
        matches!(self.from.read(&mut rest), Ok(0))
    }
}

#[test]
fn requests_are_answered_and_connections_stay() {
    let server = start("requests", SERVER, false);
    let answer = server.get("/");
    assert_eq!((answer.status, answer.body.as_str()), (200, "hello"));
    assert_eq!(
        answer.header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    let date = answer.header("date").expect("a date");
    assert!(date.ends_with(" GMT") && date.len() == 29, "{date}");
    assert_eq!(server.get("/nowhere").status, 404);
    let query = server.get("/query?a=1+2%21&c=3&b");
    assert_eq!(query.body, "Some(\"1 2!\") Some(\"\")");
    let header = server.ask(b"GET /header HTTP/1.1\r\nHost: t\r\nX-TEST:  v w \r\n\r\n");
    assert_eq!(header.body, "Some(\"v w\")");
    let made = server.ask(b"PUT /a%20b HTTP/1.1\r\nHost: t\r\nContent-Length: 0\r\n\r\n");
    assert_eq!((made.status, made.body.as_str()), (201, "made /a b"));
    assert_eq!(made.header("x-made"), Some("yes"));
    let moved = server.get("/moved");
    assert_eq!((moved.status, moved.header("location")), (302, Some("/")));
    let whole = server.ask(b"GET http://example.test/query HTTP/1.1\r\nHost: t\r\n\r\n");
    assert_eq!(whole.body, "None None");

    // Several requests, sent one after the other and all at once.
    let mut stream = server.connect();
    let mut send = stream.try_clone().expect("another handle");
    let mut answers = Answers::new(stream.try_clone().expect("another handle"));
    for _ in 0..3 {
        send.write_all(b"GET / HTTP/1.1\r\nHost: t\r\n\r\n")
            .expect("send");
        assert_eq!(answers.next().body, "hello");
    }
    let post = "POST /echo HTTP/1.1\r\nHost: t\r\nContent-Length: 3\r\n\r\none";
    let all = format!("{post}\r\n{post}GET / HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n");
    stream.write_all(all.as_bytes()).expect("send");
    assert_eq!(answers.next().body, "one");
    assert_eq!(answers.next().body, "one");
    let last = answers.next();
    assert_eq!(
        (last.body.as_str(), last.header("connection")),
        ("hello", Some("close"))
    );
    assert!(answers.is_over());

    // What HTTP/1.0 asks for is answered and closed, unless it asks to go on.
    let mut old = server.connect();
    old.write_all(b"GET / HTTP/1.0\r\n\r\n").expect("send");
    let mut answers = Answers::new(old);
    assert_eq!(answers.next().body, "hello");
    assert!(answers.is_over());
}

#[test]
fn head_has_the_headers_and_no_body() {
    let server = start("head", SERVER, false);
    let mut stream = server.connect();
    stream
        .write_all(
            b"HEAD / HTTP/1.1\r\nHost: t\r\n\r\nGET / HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n",
        )
        .expect("send");
    let mut answers = Answers::new(stream);
    let head = answers.head();
    assert_eq!(
        (head.status, head.header("content-length")),
        (200, Some("5"))
    );
    // The next answer follows at once.
    assert_eq!(answers.next().body, "hello");
    assert!(answers.is_over());
}

#[test]
fn bodies_in_chunks_are_put_together() {
    let server = start("chunks", SERVER, false);
    let head = "POST /echo HTTP/1.1\r\nHost: t\r\nTransfer-Encoding: chunked\r\n\r\n";
    let body = "4\r\nWiki\r\n5;name=value\r\npedia\r\n0\r\nX-Trailer: t\r\n\r\n";
    assert_eq!(
        server.ask(format!("{head}{body}").as_bytes()).body,
        "Wikipedia"
    );
    // One byte at a time, and the server answers others meanwhile.
    let mut slow = server.connect();
    let whole = format!("{head}{body}");
    for (i, byte) in whole.bytes().enumerate() {
        slow.write_all(&[byte]).expect("send");
        if i % 20 == 0 {
            thread::sleep(Duration::from_millis(5));
            assert_eq!(server.get("/").body, "hello");
        }
    }
    assert_eq!(Answers::new(slow).next().body, "Wikipedia");
    // A large body that waits to be asked for.
    let mut stream = server.connect();
    stream
        .write_all(b"POST /echo HTTP/1.1\r\nHost: t\r\nContent-Length: 700000\r\nExpect: 100-continue\r\n\r\n")
        .expect("send");
    let mut send = stream.try_clone().expect("another handle");
    let mut answers = Answers::new(stream);
    assert_eq!(answers.head().status, 100);
    send.write_all(&vec![b'a'; 700000]).expect("send");
    let echoed = answers.next();
    assert_eq!((echoed.status, echoed.body.len()), (200, 700000));
}

#[test]
fn broken_and_hostile_requests_are_refused_and_the_connection_closed() {
    let server = start("hostile", SERVER, false);
    let with = |headers: &str| format!("POST /echo HTTP/1.1\r\nHost: t\r\n{headers}\r\n\r\n");
    let line = |first: &str| format!("{first}\r\nHost: t\r\n\r\n");
    let chunked = |body: &str| format!("{}{body}", with("Transfer-Encoding: chunked"));
    let cases: Vec<(String, u16)> = vec![
        (line("GET /"), 400),
        (line("GET  / HTTP/1.1"), 400),
        (line("G(T / HTTP/1.1"), 400),
        (line("GET / HTTP/2.0"), 505),
        (line("GET / FTP/1.1"), 400),
        (line("GET nowhere HTTP/1.1"), 400),
        (line("GET /a\tb HTTP/1.1"), 400),
        (line("GET /../secret HTTP/1.1"), 400),
        (line("GET /files/%2e%2e/secret.txt HTTP/1.1"), 400),
        (line("GET /files/..%5csecret.txt HTTP/1.1"), 400),
        (line("GET /%00 HTTP/1.1"), 400),
        (line("GET /%zz HTTP/1.1"), 400),
        (line(&format!("GET /{} HTTP/1.1", "a".repeat(9000))), 414),
        ("GET / HTTP/1.1\r\n\r\n".to_string(), 400),
        (with("Host: other"), 400),
        ("GET / HTTP/1.1\nHost: t\n\n".to_string(), 400),
        (with("Content-Length: -1"), 400),
        (with("Content-Length: +1"), 400),
        (with("Content-Length: 1, 1"), 400),
        (with("Content-Length: 0x10"), 400),
        (with("Content-Length:"), 400),
        (with("Content-Length: 1\r\nContent-Length: 1"), 400),
        (with("Content-Length: 99999999999999999999999999"), 413),
        (with("Content-Length: 1048577"), 413),
        (with("Content-Length: 4\r\nTransfer-Encoding: chunked"), 400),
        (with("Transfer-Encoding: gzip"), 501),
        (with("Transfer-Encoding: gzip, chunked"), 501),
        (
            with("Transfer-Encoding: chunked\r\nTransfer-Encoding: chunked"),
            501,
        ),
        (with("Name : value"), 400),
        (with("A: b\r\n folded"), 400),
        (with("no colon"), 400),
        (with("A: \u{1}"), 400),
        (with("A: b\rc"), 400),
        (with("A: b\r\n".repeat(200).trim_end()), 431),
        (with(&format!("A: {}", "b".repeat(20000))), 431),
        (chunked("x\r\n"), 400),
        (chunked("-1\r\n"), 400),
        (chunked("ffffffffffffffff\r\n"), 400),
        (chunked("100001\r\n"), 413),
        (chunked("1\r\nab\r\n"), 400),
        (chunked("1;a\nb\r\nx\r\n0\r\n\r\n"), 400),
        (chunked("0\r\nT: a\nb\r\n\r\n"), 400),
        (chunked(&"1".repeat(5000)), 400),
        (chunked(&format!("0\r\n{}", "T: t\r\n".repeat(4000))), 431),
    ];
    for (request, status) in cases {
        let mut stream = server.connect();
        stream.write_all(request.as_bytes()).expect("send");
        let mut answers = Answers::new(stream);
        let answer = answers.next();
        let shown: String = request.chars().take(120).collect();
        assert_eq!(answer.status, status, "{shown:?}");
        assert_eq!(answer.header("connection"), Some("close"), "{shown:?}");
        assert!(answers.is_over(), "{shown:?}");
    }
    assert_eq!(server.get("/").body, "hello");
}

#[test]
fn an_answer_cannot_be_split_and_files_stay_in_their_folder() {
    let server = start("files", SERVER, false);
    let split = server.get("/inject");
    assert_eq!(
        (
            split.status,
            split.header("set-cookie"),
            split.header("x-bad")
        ),
        (500, None, None)
    );
    let file = server.get("/files/a.txt");
    assert_eq!((file.status, file.body.as_str()), (200, "file a"));
    assert_eq!(server.get("/files/common.txt").body, "not a device");
    let index = server.get("/files/sub/");
    assert_eq!(index.body, "<p>index</p>");
    assert_eq!(
        index.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    for path in [
        "/files/secret.txt",
        "/files/nothing",
        "/files/sub",
        "/files/CON",
        "/files/nul.txt",
        "/files/com1",
        "/files/LPT9.txt",
        "/files/.env",
        "/files/a.txt.",
        "/files/a.txt%20",
        "/files/a.txt::$DATA",
        "/files//etc/passwd",
        "/files/C:/Windows/win.ini",
    ] {
        assert_eq!(server.get(path).status, 404, "{path}");
    }
}

#[test]
fn many_clients_and_one_that_never_reads_do_not_hold_up_others() {
    let server = start("many", SERVER, false);
    // Asks for far more than fits into the buffers of a connection, and reads nothing.
    let mut deaf = server.connect();
    deaf.write_all(&b"GET /big HTTP/1.1\r\nHost: t\r\n\r\n".repeat(50))
        .expect("send");
    let half = {
        let mut stream = server.connect();
        stream.write_all(b"GET / HTTP/1.1\r\nHo").expect("send");
        stream
    };
    let mut waiting: Vec<TcpStream> = (0..300).map(|_| server.connect()).collect();
    let before = Instant::now();
    for stream in waiting.iter_mut().rev() {
        stream
            .write_all(b"GET / HTTP/1.1\r\nHost: t\r\n\r\n")
            .expect("send");
    }
    for stream in waiting {
        assert_eq!(Answers::new(stream).next().body, "hello");
    }
    assert!(before.elapsed() < PATIENCE);
    // The one that did not read gets all of it once it does.
    let mut answers = Answers::new(deaf);
    for _ in 0..50 {
        assert_eq!(answers.next().body.len(), 1000000);
    }
    drop(half);
    // A client that ends its side after asking is still answered.
    let mut done = server.connect();
    done.write_all(b"GET /big HTTP/1.1\r\nHost: t\r\n\r\n")
        .expect("send");
    done.shutdown(Shutdown::Write).expect("end this side");
    let mut answers = Answers::new(done);
    assert_eq!(answers.next().body.len(), 1000000);
    assert!(answers.is_over());
}

#[test]
fn slow_and_idle_clients_are_let_go() {
    let server = start("slow", SERVER, true);
    // A request that does not arrive in time, however steadily it trickles in.
    let mut slow = server.connect();
    let mut send = slow.try_clone().expect("another handle");
    let trickle = thread::spawn(move || {
        for byte in b"GET / HTTP/1.1\r\nHost: t\r\nA: aaaaaaaaaaaaaaaaaaaaaaaaaa" {
            if send.write_all(&[*byte]).is_err() {
                break;
            }
            thread::sleep(Duration::from_millis(40));
        }
    });
    let before = Instant::now();
    let mut answers = Answers::new(slow.try_clone().expect("another handle"));
    assert_eq!(answers.next().status, 408);
    assert!(before.elapsed() < Duration::from_secs(5));
    assert!(answers.is_over());
    let _ = slow.flush();
    trickle.join().expect("no panic");
    // One that sends nothing is closed without a word.
    let idle = server.connect();
    assert!(Answers::new(idle).is_over());
    // More connections than are kept: the ones that wait longest make room.
    let silent: Vec<TcpStream> = (0..12).map(|_| server.connect()).collect();
    assert_eq!(server.get("/").body, "hello");
    drop(silent);
    assert_eq!(server.get("/").body, "hello");
}

/// Answers each connection with the next of `answers` and gives what was asked.
fn test_server(answers: Vec<Vec<u8>>) -> (u16, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listen");
    let port = listener.local_addr().expect("address").port();
    let asked = thread::spawn(move || {
        let mut asked = Vec::new();
        for answer in answers {
            let (stream, _) = listener.accept().expect("a client");
            stream.set_read_timeout(Some(PATIENCE)).expect("limit");
            let mut from = BufReader::new(stream);
            let mut request = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                from.read_line(&mut line).expect("a request");
                if let Some(value) = line.strip_prefix("Content-Length: ") {
                    length = value.trim().parse().expect("a length");
                }
                request.push_str(&line);
                if line == "\r\n" || line.is_empty() {
                    break;
                }
            }
            let mut body = vec![0; length];
            from.read_exact(&mut body).expect("the body");
            request.push_str(&String::from_utf8_lossy(&body));
            asked.push(request);
            let mut to = from.into_inner();
            if answer.is_empty() {
                // Says nothing until the client gives up.
                let mut rest = [0; 1];
                let _ = to.read(&mut rest);
                continue;
            }
            // In pieces, as a slow line delivers it.
            for piece in answer.chunks(7) {
                if to.write_all(piece).is_err() {
                    break;
                }
            }
        }
        asked
    });
    (port, asked)
}

const CLIENT: &str = r#"
fn show(r: result<Response, string>) uses io {
    match r {
        ok(r) => print("{r.status} {r.body:?} {r.header(\"x-a\"):?}"),
        err(why) => print("error: {why}"),
    }
}

fn main() {
    let base = clone(args()[0]);
    show(http_get(base + "/length"));
    show(http_get(base + "/chunked"));
    show(http_get(base + "/until-close"));
    show(http_get(base + "/cut"));
    show(http_get(base + "/cut-chunks"));
    let secret = [("Authorization", "token"), ("X-Kept", "k")];
    show(http_request("POST", base + "/see-other", secret, "payload", 5000));
    show(http_request("PUT", base + "/again", secret, "payload", 5000));
    show(http_get(base + "/round"));
    show(http_get(base + "/not-http"));
    show(http_request("GET", base + "/silent", [], "", 300));
    show(http_get("https://user@localhost/"));
    show(http_get("127.0.0.1/"));
    show(http_request("GET", base, [("A", "b\nc: d")], "", 100));
}
"#;

#[test]
fn the_client_reads_what_servers_send() {
    let ok = |headers: &str, body: &str| {
        format!("HTTP/1.1 200 OK\r\n{headers}\r\n\r\n{body}").into_bytes()
    };
    let moved = |status: u16, to: &str| {
        format!("HTTP/1.1 {status} Moved\r\nLocation: {to}\r\nContent-Length: 0\r\n\r\n")
            .into_bytes()
    };
    let (other, other_asked) = test_server(vec![ok("Content-Length: 5", "there")]);
    let mut answers = vec![
        b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nX-A: a\r\nContent-Length: 4\r\n\r\nbodyMORE"
            .to_vec(),
        ok(
            "Transfer-Encoding: chunked",
            "3\r\nabc\r\nA;x=1\r\n0123456789\r\n0\r\n\r\n",
        ),
        ok("Connection: close", "to the end"),
        ok("Content-Length: 10", "short"),
        ok("Transfer-Encoding: chunked", "9\r\nshort"),
        moved(303, &format!("http://127.0.0.1:{other}/there")),
        moved(307, "next?q=1"),
        ok("Content-Length: 5", "again"),
    ];
    answers.extend((0..11).map(|_| moved(302, "/round")));
    answers.push(b"SSH-2.0-something\r\n\r\n".to_vec());
    answers.push(Vec::new());
    let (port, asked) = test_server(answers);
    let (folder, exe) = build("client", CLIENT);
    let ran = graft::runner::run(
        &exe,
        &graft::runner::Input {
            args: vec![format!("http://127.0.0.1:{port}")],
            ..graft::runner::Input::default()
        },
        PATIENCE,
        1 << 20,
    )
    .expect("run");
    let _ = std::fs::remove_dir_all(folder);
    assert!(!ran.timed_out, "{}", ran.stdout);
    let said: Vec<&str> = ran.stdout.lines().collect();
    let expected = [
        "200 \"body\" Some(\"a\")",
        "200 \"abc0123456789\" None",
        "200 \"to the end\" None",
        "error: the server closed the connection before the answer was complete",
        "error: the server closed the connection before the answer was complete",
        "200 \"there\" None",
        "200 \"again\" None",
        "redirects more than ten times",
        "error: the server did not answer in HTTP/1",
        "error: timed out",
        "do not belong into the address",
        "does not start with",
        "cannot be sent",
    ];
    assert_eq!(said.len(), expected.len(), "{}", ran.stdout);
    for (line, part) in said.iter().zip(expected) {
        assert!(line.contains(part), "{line} / {part}\n{}", ran.stdout);
    }
    let asked = asked.join().expect("the server");
    assert!(
        asked[0].starts_with("GET /length HTTP/1.1\r\nHost: 127.0.0.1:"),
        "{}",
        asked[0]
    );
    // 303: asked for, without the body, and the secret stays behind at another server.
    let other = other_asked.join().expect("the other server");
    assert!(other[0].starts_with("GET /there "), "{}", other[0]);
    assert!(
        other[0].contains("X-Kept: k") && !other[0].contains("token"),
        "{}",
        other[0]
    );
    assert!(!other[0].contains("payload"), "{}", other[0]);
    // 307: the same request once more.
    assert!(asked[7].starts_with("PUT /next?q=1 "), "{}", asked[7]);
    assert!(
        asked[7].contains("token") && asked[7].ends_with("payload"),
        "{}",
        asked[7]
    );
}

/// Runs a shell in Linux (through WSL on Windows) with `files` in its folder.
fn in_linux(name: &str, files: &[(&str, Vec<u8>)], script: &str) -> String {
    let folder = scratch_dir(name);
    for (file, content) in files {
        std::fs::write(folder.join(file), content).expect("write");
    }
    let mut command = if cfg!(windows) {
        let mut c = Command::new("wsl.exe");
        c.args(["timeout", "60", "bash", "-s"]);
        c
    } else {
        let mut c = Command::new("timeout");
        c.args(["60", "bash", "-s"]);
        c
    };
    command
        .current_dir(&folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut child = command.spawn().expect("a shell");
    let script = format!(
        "work=$(mktemp -d); cp ./* \"$work\"/; cd \"$work\"; chmod +x ./*\n{script}\ncd /; rm -rf \"$work\"\n"
    );
    let mut to = child.stdin.take().expect("a pipe");
    to.write_all(script.as_bytes()).expect("the script");
    drop(to);
    let out = child.wait_with_output().expect("the shell ends");
    let _ = std::fs::remove_dir_all(folder);
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn elf(src: &str) -> Vec<u8> {
    compile_for(Os::Linux, src).unwrap_or_else(|d| panic!("{}", d[0].to_human()))
}

#[test]
fn server_and_client_work_on_linux() {
    if !linux::available() {
        return;
    }
    let client = r#"
fn main() {
    let base = clone(args()[0]);
    print(http_get(base + "/").map(|r| r.body));
    print(http_post(base + "/echo", "posted").map(|r| r.body));
    print(http_get(base + "/moved").map(|r| r.body));
    print(http_get(base + "/big").map(|r| r.body.len()));
    print(http_get(base + "/files/a.txt").map(|r| r.body));
    print(http_get("http://localhost:1/").map(|r| r.status));
    print(http_get("https://localhost/").map_err(|why| why.starts_with("https needs TLS")));
}
"#;
    let script = "mkdir served; printf 'file a' > served/a.txt
timeout 30 ./server served > port & server=$!
for i in $(seq 200); do [ -s port ] && break; sleep 0.05; done
./client http://localhost:$(cat port)
kill $server";
    let out = in_linux(
        "linux-http",
        &[("server", elf(SERVER)), ("client", elf(client))],
        script,
    );
    let want = "Ok(\"hello\")\nOk(\"posted\")\nOk(\"hello\")\nOk(1000000)\nOk(\"file a\")\n\
        Err(\"cannot connect to `localhost:1`: connection refused\")\nErr(true)\n";
    assert_eq!(out, want);
}

/// A name server that knows one name, `known.test`, by way of another one.
const NAMES: &str = r#"
import socket
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.bind(("127.0.0.1", 53))
s.settimeout(30)
open("ready", "w").write("y")
def name(text):
    return b"".join(bytes([len(p)]) + p.encode() for p in text.split(".")) + b"\0"
while True:
    data, who = s.recvfrom(512)
    end = data.index(b"\0", 12) + 1
    asked = data[12:end]
    kind = data[end + 1]
    known = asked == name("known.test")
    answers = []
    if known and kind == 1:
        alias = name("other.test")
        answers.append(b"\xc0\x0c\0\x05\0\x01\0\0\0\x3c" + len(alias).to_bytes(2, "big") + alias)
        answers.append(alias + b"\0\x01\0\x01\0\0\0\x3c\0\x04\x7f\0\0\x01")
    flags = b"\x81\x80" if known else b"\x81\x83"
    head = data[:2] + flags + b"\0\x01" + len(answers).to_bytes(2, "big") + b"\0\0\0\0"
    s.sendto(head + data[12:end + 4] + b"".join(answers), who)
"#;

/// Linux programs have no C library to ask for the address of a name. Here they get a
/// network of their own with a name server in it, where the system allows that.
#[test]
fn names_are_asked_of_the_name_server_on_linux() {
    if !linux::available() {
        return;
    }
    let program = r#"
fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    for host in ["known.test", "known", "from.hosts", "unknown.test"] {
        match TcpStream::connect((clone(host), port)) {
            ok(stream) => print("{host}: {stream.peer_addr().unwrap().ip()}"),
            err(why) => print(why.to_string().contains("Name or service not known")),
        }
    }
}
"#;
    let script = "if ! unshare -rmn true 2>/dev/null || ! command -v python3 ip >/dev/null; then echo skipped; else
printf 'nameserver 127.0.0.1\\nsearch test\\n' > resolv.conf
printf '127.0.0.1 localhost\\n127.0.0.1 other From.Hosts # a comment\\n' > hosts
unshare -rmn sh -c 'ip link set lo up
mount --bind resolv.conf /etc/resolv.conf && mount --bind hosts /etc/hosts || exit 1
timeout 30 python3 -I dns.py & dns=$!
for i in $(seq 200); do [ -s ready ] && break; sleep 0.05; done
./program
kill $dns'
fi";
    let out = in_linux(
        "linux-names",
        &[
            ("program", elf(program)),
            ("dns.py", NAMES.as_bytes().to_vec()),
        ],
        script,
    );
    if out.trim() != "skipped" {
        assert_eq!(
            out,
            "known.test: 127.0.0.1\nknown: 127.0.0.1\nfrom.hosts: 127.0.0.1\ntrue\n"
        );
    }
}

#[test]
fn what_a_program_has_open_is_closed_with_its_variable() {
    let src = r#"
fn once() -> result<unit, string> uses io {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let mut client = TcpStream::connect(listener.local_addr()?)?;
    let (server, _) = listener.accept()?;
    let copy = server.try_clone()?;
    let both = [copy, server];
    client.write_all("x\ny\n".as_bytes())?;
    let mut line = "";
    both[1].read_line(&mut line)?;
    let again = clone(client);
    drop(client);
    drop(again);
    let mut rest = "";
    both[1].read_to_string(&mut rest)?;
    // The end of the connection is only seen when every handle of the client is gone.
    assert_eq(line + rest, "x\ny\n");
    ok()
}

fn main() {
    once().unwrap();
    let before = heap_live();
    // Every connection keeps a port busy for minutes.
    for _ in 0..300 {
        once().unwrap();
    }
    print(heap_live() - before);
}
"#;
    for ran in common::run_everywhere("closed", src, "") {
        assert_eq!((ran.out.as_str(), ran.code), ("0\n", 0), "{}", ran.err);
    }
}
