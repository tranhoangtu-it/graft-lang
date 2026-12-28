//! Times the edit-check loop two ways on a synthetic project:
//! one `graft` process per step (what a script or an agent does without the
//! server) and one long-lived `graft serve` talking over pipes.
//!
//! Run: `cargo build --release && cargo run --release --example serve_bench -- 2000 300`

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use graft::json::{self, Json};

fn graft_binary() -> PathBuf {
    if let Ok(p) = std::env::var("GRAFT_BIN") {
        return PathBuf::from(p);
    }
    let exe = std::env::current_exe().expect("current exe");
    // target/release/examples/serve_bench.exe -> target/release/graft.exe
    let dir = exe.parent().and_then(Path::parent).expect("target dir");
    dir.join(format!("graft{}", std::env::consts::EXE_SUFFIX))
}

struct Stats {
    median: Duration,
    p99: Duration,
}

fn stats(mut samples: Vec<Duration>) -> Stats {
    samples.sort();
    let at = |q: f64| samples[((samples.len() - 1) as f64 * q).round() as usize];
    Stats {
        median: at(0.5),
        p99: at(0.99),
    }
}

fn micros(d: Duration) -> f64 {
    d.as_secs_f64() * 1e6
}

fn show(d: Duration) -> String {
    if d.as_secs_f64() >= 0.001 {
        format!("{:.2} ms", d.as_secs_f64() * 1e3)
    } else {
        format!("{:.0} us", micros(d))
    }
}

fn run_cli(graft: &Path, args: &[&str]) -> Duration {
    let started = Instant::now();
    let out = Command::new(graft).args(args).output().expect("run graft");
    let took = started.elapsed();
    assert!(
        out.status.success(),
        "graft {args:?} failed: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    took
}

fn median_cli(graft: &Path, args: &[&str], runs: usize) -> Duration {
    run_cli(graft, args); // warm the file cache
    stats((0..runs).map(|_| run_cli(graft, args)).collect()).median
}

struct Server {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Server {
    fn start(graft: &Path) -> Server {
        let mut child = Command::new(graft)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start graft serve");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));
        Server {
            child,
            stdin,
            stdout,
        }
    }

    /// Sends one request; returns the parsed reply and the round-trip time
    /// (writing the line, the server's work, reading the line).
    fn ask(&mut self, request: &str) -> (Json, Duration) {
        let started = Instant::now();
        writeln!(self.stdin, "{request}").expect("write request");
        self.stdin.flush().expect("flush");
        let mut line = String::new();
        self.stdout.read_line(&mut line).expect("read reply");
        let took = started.elapsed();
        let reply = json::parse(line.trim()).unwrap_or_else(|e| panic!("bad reply `{line}`: {e}"));
        (reply, took)
    }

    fn ask_ok(&mut self, request: &str) -> (Json, Duration) {
        let (reply, took) = self.ask(request);
        assert_eq!(
            reply.get("ok"),
            Some(&Json::Bool(true)),
            "{request} -> {reply:?}"
        );
        (reply, took)
    }
}

fn node_hash(server: &mut Server, function: &str, path: &str) -> String {
    let (reply, _) = server.ask_ok(&format!("{{\"cmd\":\"tree\",\"fn\":\"{function}\"}}"));
    reply
        .get("nodes")
        .and_then(Json::as_arr)
        .and_then(|nodes| {
            nodes
                .iter()
                .find(|n| n.get("path").and_then(Json::as_str) == Some(path))
        })
        .and_then(|n| n.get("hash").and_then(Json::as_str))
        .unwrap_or_else(|| panic!("no node {path}"))
        .to_string()
}

fn replace(path: &str, hash: &str, with: &str) -> String {
    format!(
        "{{\"cmd\":\"patch\",\"patch\":[{{\"op\":\"replace\",\"at\":\"{path}\",\"expect_hash\":\"{hash}\",\"with\":\"{with}\"}}]}}"
    )
}

/// The functions of `gen-bench` stand in files of 500, and every file is a module.
fn name_of(function: usize) -> String {
    format!("m{:05}::f{function}", function / 500)
}

fn server_us(reply: &Json) -> Duration {
    Duration::from_micros(match reply.get("us") {
        Some(Json::Num(n)) => *n as u64,
        _ => 0,
    })
}

struct Row {
    label: &'static str,
    round_trip: Stats,
    inside: Stats,
}

fn measure(rows: &mut Vec<Row>, label: &'static str, samples: Vec<(Duration, Duration)>) {
    let (rt, inside): (Vec<_>, Vec<_>) = samples.into_iter().unzip();
    rows.push(Row {
        label,
        round_trip: stats(rt),
        inside: stats(inside),
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let functions: usize = args.first().and_then(|a| a.parse().ok()).unwrap_or(2000);
    let iterations: usize = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(300);
    let graft = graft_binary();
    assert!(graft.exists(), "build graft first: {}", graft.display());

    let dir = std::env::temp_dir().join(format!("graft-bench-{functions}"));
    let _ = std::fs::remove_dir_all(&dir);
    let dir_text = dir.display().to_string().replace('\\', "/");
    run_cli(&graft, &["gen-bench", &functions.to_string(), &dir_text]);
    println!(
        "project: {functions} functions in {} files",
        functions.div_ceil(500) + 1
    );

    // One process per step: start, read, parse, check, exit.
    let check_cli = median_cli(&graft, &["check", &dir_text], 9);
    let exe_path = dir
        .join("bench.exe")
        .display()
        .to_string()
        .replace('\\', "/");
    let build_cli = median_cli(&graft, &["build", &dir_text, "-o", &exe_path], 5);

    // The same project in one long-lived server.
    let mut server = Server::start(&graft);
    let (open, open_time) = server.ask_ok(&format!("{{\"cmd\":\"open\",\"path\":\"{dir_text}\"}}"));
    assert_eq!(open.get("errors"), Some(&Json::Num(0.0)), "{open:?}");

    // Node to edit: the `x + 7` in f7; 7 and 8 are both valid there.
    let edited = name_of(7);
    let target = &format!("{edited}/body/1/init/rhs");
    let h7 = node_hash(&mut server, &edited, target);
    server.ask_ok(&replace(target, &h7, "8"));
    let h8 = node_hash(&mut server, &edited, target);
    server.ask_ok(&replace(target, &h8, "7"));

    let mut rows = Vec::new();

    // 1. Change a literal, get the verdict (clean project).
    let mut samples = Vec::new();
    for i in 0..iterations {
        let (from, to) = if i % 2 == 0 { (&h7, "8") } else { (&h8, "7") };
        let (reply, took) = server.ask_ok(&replace(target, from, to));
        assert_eq!(reply.get("errors"), Some(&Json::Num(0.0)));
        assert_eq!(reply.get("rechecked"), Some(&Json::Num(1.0)));
        samples.push((took, server_us(&reply)));
    }
    measure(&mut rows, "edit one function, project stays clean", samples);

    // 2. Break it (the reply carries the diagnostic), then repair it.
    server.ask_ok(&replace(target, &h7, "true"));
    let h_true = node_hash(&mut server, &edited, target);
    server.ask_ok(&replace(target, &h_true, "7"));
    let (mut broke, mut fixed) = (Vec::new(), Vec::new());
    for _ in 0..iterations {
        let (reply, took) = server.ask_ok(&replace(target, &h7, "true"));
        assert_eq!(reply.get("errors"), Some(&Json::Num(1.0)), "{reply:?}");
        broke.push((took, server_us(&reply)));
        let (reply, took) = server.ask_ok(&replace(target, &h_true, "7"));
        assert_eq!(reply.get("errors"), Some(&Json::Num(0.0)));
        fixed.push((took, server_us(&reply)));
    }
    measure(
        &mut rows,
        "edit introduces an error (diagnostic returned)",
        broke,
    );
    measure(&mut rows, "edit repairs it", fixed);

    // 3. Add a function at the end, then take it away again.
    let (mut added, mut removed) = (Vec::new(), Vec::new());
    for i in 0..iterations.min(100) {
        let body = format!("fn extra{i}(a: i64) -> i64 {{\\n    return a + 1;\\n}}\\n");
        let add = format!("{{\"cmd\":\"patch\",\"patch\":[{{\"op\":\"insert\",\"at\":\"\",\"with\":\"{body}\"}}]}}");
        let (reply, took) = server.ask_ok(&add);
        assert_eq!(reply.get("errors"), Some(&Json::Num(0.0)), "{reply:?}");
        added.push((took, server_us(&reply)));
        let hash = node_hash(&mut server, &format!("extra{i}"), &format!("extra{i}"));
        let delete = format!("{{\"cmd\":\"patch\",\"patch\":[{{\"op\":\"delete\",\"at\":\"extra{i}\",\"expect_hash\":\"{hash}\"}}]}}");
        let (reply, took) = server.ask_ok(&delete);
        removed.push((took, server_us(&reply)));
    }
    measure(&mut rows, "add a function at the end", added);
    measure(&mut rows, "remove the function added last", removed);

    // 3b. Remove a function from the middle: its caller now has an error, and
    //     putting the function back clears it.
    let middle = functions / 2 + 250; // inside a file, not at its edge
    let name = name_of(middle);
    let (printed, _) = server.ask_ok(&format!("{{\"cmd\":\"print\",\"fn\":\"{name}\"}}"));
    let source = printed
        .get("text")
        .and_then(Json::as_str)
        .expect("text")
        .to_string();
    let (mut removed_mid, mut restored) = (Vec::new(), Vec::new());
    for _ in 0..iterations.min(30) {
        let hash = node_hash(&mut server, &name, &name);
        let delete = format!("{{\"cmd\":\"patch\",\"patch\":[{{\"op\":\"delete\",\"at\":\"{name}\",\"expect_hash\":\"{hash}\"}}]}}");
        let (reply, took) = server.ask_ok(&delete);
        assert_eq!(
            reply.get("errors"),
            Some(&Json::Num(1.0)),
            "the caller breaks: {reply:?}"
        );
        assert_eq!(
            reply.get("rechecked"),
            Some(&Json::Num(1.0)),
            "only the caller: {reply:?}"
        );
        removed_mid.push((took, server_us(&reply)));
        let put_back = format!("{{\"cmd\":\"patch\",\"patch\":[{{\"op\":\"insert\",\"at\":\"\",\"index\":{middle},\"with\":{}}}]}}", json::escape(&source));
        let (reply, took) = server.ask_ok(&put_back);
        assert_eq!(reply.get("errors"), Some(&Json::Num(0.0)), "{reply:?}");
        restored.push((took, server_us(&reply)));
    }
    measure(
        &mut rows,
        "remove a function from the middle (its caller breaks)",
        removed_mid,
    );
    measure(&mut rows, "put it back (caller is fine again)", restored);

    // 4. Build after a one-function edit: only that function is compiled again.
    //    Writing the program over an existing .exe is slow on Windows (the OS,
    //    not the compiler), so time that apart from writing a new file.
    let build = format!("{{\"cmd\":\"build\",\"out\":\"{exe_path}\"}}");
    let (first, first_time) = server.ask_ok(&build);
    let mut literal_is_7 = true;
    let mut flip = |server: &mut Server| {
        let (from, to) = if literal_is_7 { (&h7, "8") } else { (&h8, "7") };
        literal_is_7 = !literal_is_7;
        server.ask_ok(&replace(target, from, to));
    };
    let (mut fresh_file, mut over_file) = (Vec::new(), Vec::new());
    for i in 0..iterations.min(30) {
        flip(&mut server);
        let new_path = dir
            .join(format!("bench-new-{i}.exe"))
            .display()
            .to_string()
            .replace('\\', "/");
        let (reply, took) = server.ask_ok(&format!("{{\"cmd\":\"build\",\"out\":\"{new_path}\"}}"));
        assert_eq!(reply.get("regenerated"), Some(&Json::Num(1.0)), "{reply:?}");
        fresh_file.push((took, server_us(&reply)));
        flip(&mut server);
        let (reply, took) = server.ask_ok(&build);
        assert_eq!(reply.get("regenerated"), Some(&Json::Num(1.0)), "{reply:?}");
        over_file.push((took, server_us(&reply)));
    }
    measure(
        &mut rows,
        "build after a one-function edit, to a new .exe",
        fresh_file,
    );
    measure(
        &mut rows,
        "build after a one-function edit, over the old .exe",
        over_file,
    );

    server.ask_ok("{\"cmd\":\"shutdown\"}");
    let _ = server.child.wait();

    println!("\none process per step (graft check / graft build):");
    println!("  check  {:>10}", show(check_cli));
    println!("  build  {:>10}", show(build_cli));
    println!(
        "\nserver: open {} ({} functions), first build {} ({} compiled)",
        show(open_time),
        functions + 1,
        show(first_time),
        first
            .get("regenerated")
            .map_or(String::new(), |r| format!("{r:?}")),
    );
    println!("\nserver, {iterations} requests each, round trip over pipes:");
    println!(
        "  {:<58} {:>10} {:>10} {:>10} {:>9}",
        "step", "median", "p99", "inside", "vs check"
    );
    for r in &rows {
        let versus = check_cli.as_secs_f64() / r.round_trip.median.as_secs_f64();
        println!(
            "  {:<58} {:>10} {:>10} {:>10} {:>8.0}x",
            r.label,
            show(r.round_trip.median),
            show(r.round_trip.p99),
            show(r.inside.median),
            versus
        );
    }
    println!("\n`inside` is the time the server reports for its own work; the rest is the pipe and the client.");
    println!("`vs check` divides the one-process `graft check` median by the server's median round trip.");
}
