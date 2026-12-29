//! `graft ide`: a browser IDE served from the compiler binary itself.
//!
//! The page (`ide.html`) is embedded; everything it does goes through the
//! `graft serve` protocol, posted to `/api`. The server is a deliberately small
//! HTTP/1.1 implementation on `std::net`: one thread per connection, keep-alive,
//! no chunked bodies. It listens on the loopback interface only, and because
//! any web page can make a browser talk to a loopback port, every request has
//! to prove it came from our own page: the `Host` header must name this
//! address (which defeats DNS rebinding) and `/api` also needs the random token
//! the page was served with (which a cross-site request cannot read).

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::json::{self, escape, Json};
use crate::package;
use crate::serve;
use crate::session::{OpenError, Session};

mod live;

use live::Live;

const PAGE: &str = include_str!("ide.html");
const TOKEN_PLACEHOLDER: &str = "__GRAFT_TOKEN__";
const MAX_HEAD_BYTES: usize = 16 * 1024;
const MAX_HEADERS: usize = 64;
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
/// A connection that sends nothing for this long is dropped.
const IDLE: Duration = Duration::from_secs(60);
/// Handlers recurse over program trees, so they get the stack the compiler's
/// own worker thread gets (reserved address space, not memory).
const HANDLER_STACK_BYTES: usize = 256 << 20;

const CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; \
                   connect-src 'self'; img-src data:; base-uri 'none'; form-action 'none'; \
                   frame-ancestors 'none'";

struct Shared {
    token: String,
    addr: SocketAddr,
    project: String,
    exe: PathBuf,
    session: Mutex<Option<Session>>,
    live: Mutex<Option<Live>>,
    stop: AtomicBool,
}

pub struct Ide {
    listener: TcpListener,
    shared: Arc<Shared>,
}

/// Where `build` puts the program: next to the sources, named like `graft build`.
fn default_exe(project: &Path) -> PathBuf {
    if let Some(named) = package::output_of(project) {
        named.with_extension("exe")
    } else if project.is_dir() {
        let name = project
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("out");
        project.join(format!("{name}.exe"))
    } else {
        project.with_extension("exe")
    }
}

/// 128 bits from the operating system's randomness (the hasher keys), mixed
/// with the clock and process id.
fn random_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    (0..2)
        .map(|round| {
            let mut h = RandomState::new().build_hasher();
            h.write_u128(nanos);
            h.write_u32(std::process::id());
            h.write_u32(round);
            format!("{:016x}", h.finish())
        })
        .collect()
}

impl Ide {
    /// Opens the project and starts listening on `port` (0 picks a free one).
    pub fn bind(project: &Path, port: u16) -> Result<Ide, String> {
        let session = match Session::open(project) {
            Ok(s) => s,
            Err(OpenError::Io(e)) => return Err(e),
            Err(OpenError::Syntax(diags)) => {
                let lines: Vec<String> = diags.iter().map(|d| d.to_human()).collect();
                return Err(format!(
                    "the project does not parse; fix it first (graft check):\n{}",
                    lines.join("\n")
                ));
            }
        };
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .map_err(|e| format!("cannot listen on 127.0.0.1:{port}: {e}"))?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        Ok(Ide {
            listener,
            shared: Arc::new(Shared {
                token: random_token(),
                addr,
                project: project.display().to_string(),
                exe: default_exe(project),
                session: Mutex::new(Some(session)),
                live: Mutex::new(None),
                stop: AtomicBool::new(false),
            }),
        })
    }

    pub fn url(&self) -> String {
        format!("http://{}/", self.shared.addr)
    }

    pub fn token(&self) -> &str {
        &self.shared.token
    }

    /// Serves until a `shutdown` request arrives.
    pub fn serve(self) -> io::Result<()> {
        for stream in self.listener.incoming() {
            if self.shared.stop.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            let shared = Arc::clone(&self.shared);
            let spawned = thread::Builder::new()
                .stack_size(HANDLER_STACK_BYTES)
                .spawn(move || connection(&shared, stream));
            if let Err(e) = spawned {
                eprintln!("ide: cannot start a handler thread: {e}");
            }
        }
        Ok(())
    }
}

struct Request {
    method: String,
    path: String,
    host: String,
    origin: Option<String>,
    token: Option<String>,
    keep_alive: bool,
    body: Vec<u8>,
}

struct Response {
    status: u16,
    reason: &'static str,
    content_type: &'static str,
    body: Vec<u8>,
    /// The server should stop once this response is on its way.
    stop: bool,
}

impl Response {
    fn new(status: u16, reason: &'static str, content_type: &'static str, body: Vec<u8>) -> Self {
        Response {
            status,
            reason,
            content_type,
            body,
            stop: false,
        }
    }

    fn text(status: u16, reason: &'static str, message: &str) -> Self {
        Self::new(
            status,
            reason,
            "text/plain; charset=utf-8",
            format!("{message}\n").into_bytes(),
        )
    }

    fn json(body: String) -> Self {
        Self::new(200, "OK", "application/json", body.into_bytes())
    }
}

/// A request that cannot be served: status, reason, message.
type Refusal = (u16, &'static str, &'static str);

/// One line, without its terminator; `None` at a clean end of the stream.
fn read_head_line(r: &mut impl BufRead, budget: &mut usize) -> Result<Option<String>, Refusal> {
    let mut line = String::new();
    let limit = (*budget + 1) as u64;
    let n = r
        .by_ref()
        .take(limit)
        .read_line(&mut line)
        .map_err(|_| (400, "Bad Request", "unreadable request"))?;
    if n == 0 {
        return Ok(None);
    }
    if n > *budget || !line.ends_with('\n') {
        return Err((
            431,
            "Request Header Fields Too Large",
            "request head too large",
        ));
    }
    *budget -= n;
    Ok(Some(line.trim_end_matches(['\r', '\n']).to_string()))
}

fn read_request(r: &mut impl BufRead) -> Result<Option<Request>, Refusal> {
    const BAD: Refusal = (400, "Bad Request", "malformed request");
    let mut budget = MAX_HEAD_BYTES;
    // Tolerate blank lines between pipelined requests.
    let start = loop {
        match read_head_line(r, &mut budget)? {
            None => return Ok(None),
            Some(l) if l.is_empty() => continue,
            Some(l) => break l,
        }
    };
    let mut parts = start.split(' ');
    let (Some(method), Some(path), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(BAD);
    };
    if !version.starts_with("HTTP/1.")
        || !path.starts_with('/')
        || !method.bytes().all(|b| b.is_ascii_uppercase())
    {
        return Err(BAD);
    }
    let mut req = Request {
        method: method.to_string(),
        path: path.to_string(),
        host: String::new(),
        origin: None,
        token: None,
        keep_alive: version == "HTTP/1.1",
        body: Vec::new(),
    };
    let mut length: Option<usize> = None;
    for _ in 0..MAX_HEADERS {
        let Some(line) = read_head_line(r, &mut budget)? else {
            return Err(BAD);
        };
        if line.is_empty() {
            let length = length.unwrap_or(0);
            if length > MAX_BODY_BYTES {
                return Err((413, "Payload Too Large", "request body too large"));
            }
            req.body = vec![0; length];
            r.read_exact(&mut req.body).map_err(|_| BAD)?;
            return Ok(Some(req));
        }
        let (name, value) = line.split_once(':').ok_or(BAD)?;
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "host" => req.host = value.to_ascii_lowercase(),
            "origin" => req.origin = Some(value.to_ascii_lowercase()),
            "x-graft-token" => req.token = Some(value.to_string()),
            "content-length" => {
                // Two different lengths is how a request gets read two ways.
                let n: usize = value.parse().map_err(|_| BAD)?;
                if length.is_some_and(|seen| seen != n) {
                    return Err(BAD);
                }
                length = Some(n);
            }
            "connection" => req.keep_alive = !value.eq_ignore_ascii_case("close"),
            "transfer-encoding" => {
                return Err((501, "Not Implemented", "chunked bodies are not supported"));
            }
            _ => {}
        }
    }
    Err((431, "Request Header Fields Too Large", "too many headers"))
}

fn write_response(out: &mut impl Write, r: &Response, keep_alive: bool) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\nContent-Security-Policy: {CSP}\r\n\
         Connection: {}\r\n\r\n",
        r.status,
        r.reason,
        r.content_type,
        r.body.len(),
        if keep_alive { "keep-alive" } else { "close" },
    );
    // One write for head and body: two small writes would wait on each other
    // (Nagle with delayed acknowledgements) for tens of milliseconds.
    let mut wire = head.into_bytes();
    wire.extend_from_slice(&r.body);
    out.write_all(&wire)?;
    out.flush()
}

fn connection(shared: &Shared, stream: TcpStream) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(IDLE));
    let Ok(read_half) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(read_half);
    let mut out = stream;
    loop {
        let (response, keep) = match read_request(&mut reader) {
            Ok(None) => return,
            Ok(Some(req)) => (route(shared, &req), req.keep_alive),
            Err((status, reason, message)) => (Response::text(status, reason, message), false),
        };
        if write_response(&mut out, &response, keep).is_err() {
            return;
        }
        if response.stop {
            shared.stop.store(true, Ordering::SeqCst);
            // `accept` is blocked; give it one connection to notice the flag.
            let _ = TcpStream::connect(shared.addr);
            return;
        }
        if !keep {
            return;
        }
    }
}

/// The names this server answers to.
fn is_our_host(shared: &Shared, host: &str) -> bool {
    let port = shared.addr.port();
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
}

fn same_token(given: &str, want: &str) -> bool {
    given.len() == want.len()
        && given
            .bytes()
            .zip(want.bytes())
            .fold(0u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

fn route(shared: &Shared, req: &Request) -> Response {
    if !is_our_host(shared, &req.host) {
        return Response::text(403, "Forbidden", "unknown host");
    }
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/" | "/index.html") => Response::new(
            200,
            "OK",
            "text/html; charset=utf-8",
            PAGE.replace(TOKEN_PLACEHOLDER, &shared.token).into_bytes(),
        ),
        ("GET", "/favicon.ico") => Response::new(204, "No Content", "image/x-icon", Vec::new()),
        ("POST", "/api") => {
            let from_our_page = req
                .origin
                .as_deref()
                .is_none_or(|o| o == format!("http://{}", req.host));
            let has_token = req
                .token
                .as_deref()
                .is_some_and(|t| same_token(t, &shared.token));
            if !from_our_page || !has_token {
                return Response::text(403, "Forbidden", "missing or wrong token");
            }
            api(shared, &req.body)
        }
        (_, "/" | "/index.html" | "/favicon.ico" | "/api") => {
            Response::text(405, "Method Not Allowed", "method not allowed")
        }
        _ => Response::text(404, "Not Found", "not found"),
    }
}

fn failure(message: &str) -> Response {
    Response::json(format!("{{\"ok\":false,\"error\":{}}}", escape(message)))
}

/// One request of the serve protocol, with the commands that would reach
/// outside the project narrowed: the page cannot choose where a program is
/// written, nor open another project.
fn api(shared: &Shared, body: &[u8]) -> Response {
    let Ok(text) = std::str::from_utf8(body) else {
        return failure("the body is not UTF-8");
    };
    let req = match json::parse(text) {
        Ok(r) => r,
        Err(e) => return failure(&format!("bad request: {e}")),
    };
    let Some(cmd) = req.get("cmd").and_then(Json::as_str) else {
        return failure("the request needs a string `cmd`");
    };
    let forwarded = match cmd {
        "info" => {
            return Response::json(format!(
                "{{\"ok\":true,\"project\":{},\"exe\":{}}}",
                escape(&shared.project),
                escape(&shared.exe.display().to_string())
            ));
        }
        "live" => return Response::json(live::answer(&shared.live, &shared.session, &req)),
        "shutdown" => {
            *shared.live.lock().unwrap_or_else(PoisonError::into_inner) = None;
            let mut r = Response::json("{\"ok\":true}".to_string());
            r.stop = true;
            return r;
        }
        "open" => return failure("this window edits one project; it cannot open another"),
        "build" => format!(
            "{{\"cmd\":\"build\",\"out\":{}}}",
            escape(&shared.exe.display().to_string())
        ),
        "run" => match req.get("timeout_ms").and_then(Json::as_usize) {
            Some(ms) => format!("{{\"cmd\":\"run\",\"timeout_ms\":{ms}}}"),
            None => "{\"cmd\":\"run\"}".to_string(),
        },
        _ => text.to_string(),
    };
    let mut session = shared
        .session
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    Response::json(serve::handle(&mut session, &forwarded).0)
}
