//! The browser IDE's server, exercised over real sockets.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use graft::ide::Ide;
use graft::json::{self, Json};

const SOURCE: &str = "fn add(a: i64, b: i64) -> i64 {\n    return a + b;\n}\n\nfn main() uses io {\n    print(add(40, 2));\n}\n";

struct Server {
    host: String,
    token: String,
    dir: PathBuf,
    thread: JoinHandle<()>,
}

fn start(tag: &str) -> Server {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "graft-ide-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("main.gft"), SOURCE).expect("write source");
    let ide = Ide::bind(&dir, 0).expect("bind");
    let host = ide
        .url()
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();
    let token = ide.token().to_string();
    let thread = thread::spawn(move || {
        ide.serve().expect("serve");
    });
    Server {
        host,
        token,
        dir,
        thread,
    }
}

struct Reply {
    status: u16,
    /// Lower-cased header lines.
    headers: String,
    body: String,
}

struct Client(BufReader<TcpStream>);

impl Client {
    fn connect(host: &str) -> Client {
        let stream = TcpStream::connect(host).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .expect("timeout");
        Client(BufReader::new(stream))
    }

    fn send_raw(&mut self, text: &str) {
        let stream = self.0.get_mut();
        stream.write_all(text.as_bytes()).expect("write");
        stream.flush().expect("flush");
    }

    fn reply(&mut self) -> Reply {
        let r = &mut self.0;
        let mut line = String::new();
        r.read_line(&mut line).expect("status line");
        let status = line
            .split(' ')
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| panic!("bad status line {line:?}"));
        let (mut headers, mut length) = (String::new(), 0usize);
        loop {
            let mut h = String::new();
            r.read_line(&mut h).expect("header");
            if h == "\r\n" {
                break;
            }
            let h = h.to_ascii_lowercase();
            if let Some(v) = h.strip_prefix("content-length:") {
                length = v.trim().parse().expect("length");
            }
            headers.push_str(&h);
        }
        let mut body = vec![0; length];
        r.read_exact(&mut body).expect("body");
        Reply {
            status,
            headers,
            body: String::from_utf8(body).expect("utf8 body"),
        }
    }

    fn request(&mut self, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Reply {
        let mut text = format!("{method} {path} HTTP/1.1\r\n");
        for (k, v) in headers {
            text.push_str(&format!("{k}: {v}\r\n"));
        }
        text.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
        self.send_raw(&text);
        self.reply()
    }
}

fn get(server: &Server, host: &str, path: &str) -> Reply {
    Client::connect(&server.host).request("GET", path, &[("Host", host)], "")
}

fn api(client: &mut Client, server: &Server, body: &str) -> Json {
    let r = client.request(
        "POST",
        "/api",
        &[("Host", &server.host), ("X-Graft-Token", &server.token)],
        body,
    );
    assert_eq!(r.status, 200, "{}", r.body);
    json::parse(&r.body).expect("a JSON reply")
}

fn quit(server: Server) {
    let mut c = Client::connect(&server.host);
    assert_eq!(
        api(&mut c, &server, "{\"cmd\":\"shutdown\"}").get("ok"),
        Some(&Json::Bool(true))
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !server.thread.is_finished() {
        assert!(Instant::now() < deadline, "the server did not stop");
        thread::sleep(Duration::from_millis(10));
    }
    server.thread.join().expect("server thread");
}

#[test]
fn the_page_goes_only_to_requests_for_this_address() {
    let s = start("page");
    let r = get(&s, &s.host, "/");
    assert_eq!(r.status, 200);
    assert!(r.headers.contains("text/html"));
    assert!(r.headers.contains("nosniff"));
    assert!(r.headers.contains("content-security-policy"));
    assert!(r.headers.contains("no-store"));
    assert!(r.body.contains("<title>Graft IDE</title>"));
    assert!(r.body.contains(&s.token), "the page carries the token");
    assert!(!r.body.contains("__GRAFT_TOKEN__"));

    let port = s.host.rsplit(':').next().expect("port");
    assert_eq!(get(&s, &format!("localhost:{port}"), "/").status, 200);
    // A name pointed at this port by somebody else (DNS rebinding) is refused.
    assert_eq!(get(&s, &format!("evil.example:{port}"), "/").status, 403);
    assert_eq!(get(&s, "127.0.0.1", "/").status, 403);
    assert_eq!(get(&s, &s.host, "/nothing").status, 404);
    let r = Client::connect(&s.host).request("DELETE", "/", &[("Host", &s.host)], "");
    assert_eq!(r.status, 405);
    assert_eq!(get(&s, &s.host, "/favicon.ico").status, 204);
    quit(s);
}

#[test]
fn the_api_needs_the_token_and_our_own_origin() {
    let s = start("auth");
    let body = "{\"cmd\":\"outline\"}";
    let post =
        |headers: &[(&str, &str)]| Client::connect(&s.host).request("POST", "/api", headers, body);
    assert_eq!(post(&[("Host", &s.host)]).status, 403, "no token");
    assert_eq!(
        post(&[("Host", &s.host), ("X-Graft-Token", "0000")]).status,
        403,
        "wrong token"
    );
    assert_eq!(
        post(&[
            ("Host", &s.host),
            ("X-Graft-Token", &s.token),
            ("Origin", "http://evil.example")
        ])
        .status,
        403,
        "right token, foreign page"
    );
    let own = format!("http://{}", s.host);
    let ok = post(&[
        ("Host", &s.host),
        ("X-Graft-Token", &s.token),
        ("Origin", &own),
    ]);
    assert_eq!(ok.status, 200, "{}", ok.body);
    assert_eq!(
        post(&[("Host", &s.host), ("X-Graft-Token", &s.token)]).status,
        200
    );
    quit(s);
}

#[test]
fn edits_go_through_one_kept_alive_connection_and_stay_inside_the_project() {
    let s = start("edit");
    let mut c = Client::connect(&s.host);
    let ok = |j: &Json| j.get("ok") == Some(&Json::Bool(true));

    let info = api(&mut c, &s, "{\"cmd\":\"info\"}");
    assert!(ok(&info));
    let exe = info
        .get("exe")
        .and_then(Json::as_str)
        .expect("exe")
        .to_string();
    assert!(
        exe.ends_with(".exe") && exe.starts_with(&s.dir.display().to_string()),
        "{exe}"
    );

    let outline = api(&mut c, &s, "{\"cmd\":\"outline\"}");
    assert_eq!(
        outline
            .get("functions")
            .and_then(Json::as_arr)
            .map(<[Json]>::len),
        Some(2)
    );

    // Break `add` through the same connection, see the error, repair it.
    let tree = api(&mut c, &s, "{\"cmd\":\"tree\",\"fn\":\"#0\"}");
    let nodes = tree.get("nodes").and_then(Json::as_arr).expect("nodes");
    let hash = nodes[0]
        .get("hash")
        .and_then(Json::as_str)
        .expect("hash")
        .to_string();
    let broken = api(
        &mut c,
        &s,
        &format!(
            "{{\"cmd\":\"patch\",\"patch\":[{{\"op\":\"replace\",\"at\":\"#0\",\"expect_hash\":\"{hash}\",\"with\":\"fn add(a: i64, b: i64) -> i64 {{ return a + c; }}\"}}]}}"
        ),
    );
    assert!(ok(&broken));
    assert_eq!(broken.get("errors"), Some(&Json::Num(1.0)), "{broken:?}");
    let refused = api(&mut c, &s, "{\"cmd\":\"build\"}");
    assert_eq!(
        refused.get("ok"),
        Some(&Json::Bool(false)),
        "no program from broken code"
    );

    // The page cannot open another project, or choose where a program goes.
    let elsewhere = start("elsewhere");
    let target = elsewhere.dir.display().to_string().replace('\\', "\\\\");
    let other = api(
        &mut c,
        &s,
        &format!("{{\"cmd\":\"open\",\"path\":\"{target}\"}}"),
    );
    assert_eq!(
        other.get("ok"),
        Some(&Json::Bool(false)),
        "a valid project, still refused"
    );
    quit(elsewhere);
    let stray = s.dir.join("stray.exe");
    let tree = api(&mut c, &s, "{\"cmd\":\"tree\",\"fn\":\"#0\"}");
    let hash = tree
        .get("nodes")
        .and_then(Json::as_arr)
        .and_then(|n| n[0].get("hash"))
        .and_then(Json::as_str)
        .expect("hash")
        .to_string();
    let fixed = api(
        &mut c,
        &s,
        &format!(
            "{{\"cmd\":\"patch\",\"patch\":[{{\"op\":\"replace\",\"at\":\"#0\",\"expect_hash\":\"{hash}\",\"with\":\"fn add(a: i64, b: i64) -> i64 {{ return a + b; }}\"}}]}}"
        ),
    );
    assert_eq!(fixed.get("errors"), Some(&Json::Num(0.0)), "{fixed:?}");
    let out = stray.display().to_string().replace('\\', "\\\\");
    let built = api(
        &mut c,
        &s,
        &format!("{{\"cmd\":\"build\",\"out\":\"{out}\"}}"),
    );
    assert!(ok(&built), "{built:?}");
    assert!(!stray.exists(), "`out` from the page is ignored");
    assert!(
        std::path::Path::new(&exe).exists(),
        "the program is built where `info` says"
    );

    #[cfg(windows)]
    {
        let ran = api(&mut c, &s, "{\"cmd\":\"run\",\"timeout_ms\":5000}");
        assert_eq!(
            ran.get("stdout")
                .and_then(Json::as_str)
                .map(|t| t.replace("\r\n", "\n")),
            Some("42\n".to_string()),
            "{ran:?}"
        );
    }

    assert!(ok(&api(&mut c, &s, "{\"cmd\":\"save\"}")));
    let saved = std::fs::read_to_string(s.dir.join("main.gft")).expect("saved");
    assert!(saved.contains("{ a + b }"), "{saved}");
    quit(s);
}

#[test]
fn bad_requests_are_refused_and_an_idle_connection_blocks_nobody() {
    let s = start("bad");
    // Somebody holds a connection open and says nothing.
    let _idle = Client::connect(&s.host);

    let mut c = Client::connect(&s.host);
    c.send_raw("this is not http\r\n\r\n");
    assert_eq!(c.reply().status, 400);
    let mut c = Client::connect(&s.host);
    c.send_raw(&format!("GET / FTP/1.0\r\nHost: {}\r\n\r\n", s.host));
    assert_eq!(c.reply().status, 400, "only HTTP/1.x");

    let head = |length: &str| {
        format!(
            "POST /api HTTP/1.1\r\nHost: {}\r\nX-Graft-Token: {}\r\nContent-Length: {length}\r\n",
            s.host, s.token
        )
    };
    let mut c = Client::connect(&s.host);
    c.send_raw(&format!("{}\r\n", head("99999999")));
    assert_eq!(c.reply().status, 413);
    let mut c = Client::connect(&s.host);
    c.send_raw(&format!("{}Content-Length: 0\r\n\r\n", head("5")));
    assert_eq!(c.reply().status, 400, "two different lengths");

    let mut c = Client::connect(&s.host);
    c.send_raw(&format!(
        "POST /api HTTP/1.1\r\nHost: {}\r\nX-Graft-Token: {}\r\nTransfer-Encoding: chunked\r\n\r\n",
        s.host, s.token
    ));
    assert_eq!(c.reply().status, 501);

    let mut c = Client::connect(&s.host);
    let bad = api(&mut c, &s, "not json");
    assert_eq!(bad.get("ok"), Some(&Json::Bool(false)));
    let unknown = api(&mut c, &s, "{\"cmd\":\"launch-missiles\"}");
    assert_eq!(unknown.get("ok"), Some(&Json::Bool(false)));
    // The same connection still works after errors.
    let outline = api(&mut c, &s, "{\"cmd\":\"outline\"}");
    assert_eq!(outline.get("ok"), Some(&Json::Bool(true)));
    quit(s);
}

#[test]
fn a_program_goes_on_while_it_is_edited() {
    let s = start("live");
    let client = std::cell::RefCell::new(Client::connect(&s.host));
    let live = |what: &str| {
        api(
            &mut client.borrow_mut(),
            &s,
            &format!("{{\"cmd\":\"live\",{what}}}"),
        )
    };
    let r = live("\"do\":\"read\"");
    assert_eq!(r.get("ok"), Some(&Json::Bool(false)), "nothing runs yet");
    let edit = |text: &str| {
        let mut client = client.borrow_mut();
        let tree = api(&mut client, &s, "{\"cmd\":\"tree\",\"fn\":\"main\"}");
        let nodes = tree.get("nodes").and_then(Json::as_arr).expect("its nodes");
        let hash = nodes[0].get("hash").and_then(Json::as_str).expect("a hash");
        let patch = format!(
            "{{\"op\":\"replace\",\"at\":\"main\",\"expect_hash\":\"{hash}\",\"with\":{}}}",
            json::escape(text)
        );
        let body = format!("{{\"cmd\":\"patch\",\"patch\":[{patch}]}}");
        let r = api(&mut client, &s, &body);
        assert_eq!(r.get("ok"), Some(&Json::Bool(true)), "{r:?}");
    };
    let main = |greeting: &str| {
        format!("fn main() uses io {{\n    let mut n = 0;\n    while let Some(line) = read_line() {{\n        n = add(n, 1);\n        print(\"{greeting}\", n, line);\n    }}\n}}\n")
    };
    edit(&main("hello"));
    assert_eq!(live("\"do\":\"start\"").get("ok"), Some(&Json::Bool(true)));
    let mut next = 0;
    let mut said = |want: &str| {
        let start = Instant::now();
        let mut all = String::new();
        while !all.contains(want) {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "{all:?} has no {want:?}"
            );
            let r = live(&format!("\"do\":\"read\",\"from\":{next}"));
            all += r.get("text").and_then(Json::as_str).expect("a text");
            next = r.get("next").and_then(Json::as_usize).expect("a place");
            thread::sleep(Duration::from_millis(5));
        }
        all
    };
    live("\"do\":\"input\",\"text\":\"một\\n\"");
    said("hello 1 một\n");
    edit(&main("xin chào"));
    let r = live("\"do\":\"apply\"");
    let told = r
        .get("told")
        .and_then(Json::as_str)
        .expect("what became of it");
    assert!(told.starts_with("main from now on"), "{told}");
    live("\"do\":\"input\",\"text\":\"a\\nb\\n\"");
    said("hello 2 a\n");
    said("xin chào 3 b\n");
    assert_eq!(live("\"do\":\"stop\"").get("ok"), Some(&Json::Bool(true)));
    assert_eq!(live("\"do\":\"read\"").get("ok"), Some(&Json::Bool(false)));
    quit(s);
}
