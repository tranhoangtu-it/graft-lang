//! Runs a program the compiler just built and collects what it printed, with a
//! time limit and a cap on the output kept: a program that loops forever or
//! prints without end must not take the caller down with it.

use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// How long to wait between checks on a running program.
const POLL: Duration = Duration::from_millis(1);

pub struct RunReport {
    /// `None` when the program was stopped for taking too long.
    pub exit: Option<i32>,
    pub timed_out: bool,
    /// What it printed, up to the cap, with invalid UTF-8 replaced.
    pub stdout: String,
    /// What it reported as errors, such as the reason of a runtime error; same cap.
    pub stderr: String,
    /// More was printed than `stdout` or `stderr` holds.
    pub truncated: bool,
    pub micros: u128,
}

/// Keeps the first `cap` bytes and reads (and drops) the rest, so a program
/// that prints a lot is never stuck on a full pipe.
fn collect(mut pipe: impl Read, cap: usize) -> (Vec<u8>, bool) {
    let mut kept = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut truncated = false;
    while let Ok(n) = pipe.read(&mut chunk) {
        if n == 0 {
            break;
        }
        let room = cap.saturating_sub(kept.len());
        kept.extend_from_slice(&chunk[..n.min(room)]);
        truncated |= n > room;
    }
    (kept, truncated)
}

pub fn run(exe: &Path, limit: Duration, cap: usize) -> io::Result<RunReport> {
    let started = Instant::now();
    let mut child = Command::new(exe)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let no_pipe = || io::Error::other("the program has no pipe to read from");
    let out = child.stdout.take().ok_or_else(no_pipe)?;
    let err = child.stderr.take().ok_or_else(no_pipe)?;
    let out = thread::spawn(move || collect(out, cap));
    let err = thread::spawn(move || collect(err, cap));
    let (exit, timed_out) = loop {
        if let Some(status) = child.try_wait()? {
            break (status.code(), false);
        }
        if started.elapsed() >= limit {
            child.kill()?;
            child.wait()?;
            break (None, true);
        }
        thread::sleep(POLL);
    };
    let kept = |reader: thread::JoinHandle<(Vec<u8>, bool)>| {
        let (bytes, truncated) = reader
            .join()
            .map_err(|_| io::Error::other("output reader panicked"))?;
        Ok::<_, io::Error>((String::from_utf8_lossy(&bytes).into_owned(), truncated))
    };
    let (stdout, out_truncated) = kept(out)?;
    let (stderr, err_truncated) = kept(err)?;
    Ok(RunReport {
        exit,
        timed_out,
        stdout,
        stderr,
        truncated: out_truncated || err_truncated,
        micros: started.elapsed().as_micros(),
    })
}
