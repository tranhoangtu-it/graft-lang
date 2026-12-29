use std::fs::OpenOptions; use std::io::{self, Write}; use std::sync::{Arc, Mutex}; use std::thread;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)] enum Level { Debug, Info, Warn }
struct Logger { level: Level, out: Mutex<Box<dyn Write + Send>>, count: Mutex<usize> }
impl Logger { fn new(level: Level, out: Box<dyn Write + Send>) -> Self { Logger { level, out: Mutex::new(out), count: Mutex::new(0) } } fn log(&self, l: Level, msg: &str) -> io::Result<()> { if l < self.level { return Ok(()); } let mut out = self.out.lock().unwrap(); writeln!(out, "[{l:?}] {msg}")?; *self.count.lock().unwrap() += 1; out.flush() } }
fn main() -> io::Result<()> {
    let screen = Logger::new(Level::Info, Box::new(io::stdout())); screen.log(Level::Debug, "no")?; screen.log(Level::Warn, "careful")?;
    let p = std::env::temp_dir().join("graft-io06.log"); let _ = std::fs::remove_file(&p); let f = OpenOptions::new().create(true).append(true).open(&p)?; let log = Arc::new(Logger::new(Level::Debug, Box::new(f)));
    let hs: Vec<_> = (0..4).map(|i| { let log = Arc::clone(&log); thread::spawn(move || { for k in 0..5 { log.log(Level::Info, &format!("t{i} {k}")).unwrap(); } }) }).collect(); for h in hs { h.join().unwrap(); }
    println!("{}", log.count.lock().unwrap()); let mut lines: Vec<String> = std::fs::read_to_string(&p)?.lines().map(String::from).collect(); lines.sort(); println!("{} {:?} {:?}", lines.len(), lines[0], lines.last()); std::fs::remove_file(&p)?; Ok(())
}
