use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

struct Queue<T> {
    items: Mutex<VecDeque<T>>,
    ready: Condvar,
    space: Condvar,
    capacity: usize,
    closed: AtomicBool,
}

impl<T> Queue<T> {
    fn with_capacity(capacity: usize) -> Arc<Self> {
        Arc::new(Queue {
            items: Mutex::new(VecDeque::with_capacity(capacity)),
            ready: Condvar::new(),
            space: Condvar::new(),
            capacity,
            closed: AtomicBool::new(false),
        })
    }

    fn push(&self, item: T) -> Result<(), T> {
        let mut items = self.items.lock().unwrap();
        while items.len() >= self.capacity {
            if self.closed.load(Ordering::Acquire) {
                return Err(item);
            }
            items = self.space.wait(items).unwrap();
        }
        items.push_back(item);
        drop(items);
        self.ready.notify_one();
        Ok(())
    }

    fn pop(&self) -> Option<T> {
        let mut items = self.items.lock().unwrap();
        loop {
            if let Some(item) = items.pop_front() {
                self.space.notify_one();
                return Some(item);
            }
            if self.closed.load(Ordering::Acquire) {
                return None;
            }
            items = self.ready.wait(items).unwrap();
        }
    }

    fn close(&self) {
        let _guard = self.items.lock().unwrap();
        self.closed.store(true, Ordering::Release);
        self.ready.notify_all();
        self.space.notify_all();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl std::str::FromStr for Level {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_uppercase().as_str() {
            "DEBUG" => Ok(Level::Debug),
            "INFO" => Ok(Level::Info),
            "WARN" | "WARNING" => Ok(Level::Warn),
            "ERROR" => Ok(Level::Error),
            other => Err(format!("unknown level: {other}")),
        }
    }
}

#[derive(Default, Debug)]
struct Stats {
    by_level: BTreeMap<Level, usize>,
    by_service: HashMap<String, Vec<u64>>,
    bad: Vec<(usize, String)>,
}

impl Stats {
    fn record(&mut self, number: usize, line: &str) {
        match parse(line) {
            Ok((level, service, ms)) => {
                *self.by_level.entry(level).or_insert(0) += 1;
                self.by_service
                    .entry(service.to_owned())
                    .or_default()
                    .push(ms);
            }
            Err(why) => self.bad.push((number, why)),
        }
    }

    fn merge(mut self, other: Stats) -> Stats {
        for (level, n) in other.by_level {
            *self.by_level.entry(level).or_default() += n;
        }
        for (service, times) in other.by_service {
            self.by_service.entry(service).or_default().extend(times);
        }
        self.bad.extend(other.bad);
        self
    }
}

fn parse(line: &str) -> Result<(Level, &str, u64), String> {
    let mut parts = line.split(' ').filter(|p| !p.is_empty());
    let level: Level = parts.next().ok_or("empty line")?.parse()?;
    let service = parts.next().ok_or_else(|| "no service".to_string())?;
    let ms = parts
        .next()
        .and_then(|p| p.strip_suffix("ms"))
        .ok_or("no time")?
        .parse::<u64>()
        .map_err(|e| format!("bad time: {e}"))?;
    Ok((level, service, ms))
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[rank]
}

fn lines() -> Vec<String> {
    let services = ["auth", "cart", "search"];
    let levels = ["INFO", "debug", "WARN", "error", "INFO"];
    let mut seed = 17u64;
    (0..500)
        .map(|i| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let r = (seed >> 33) as usize;
            match i % 97 {
                13 => "FATAL auth 1ms".to_string(),
                29 => String::new(),
                55 => "INFO cart xms".to_string(),
                _ => format!("{} {} {}ms", levels[r % 5], services[r / 7 % 3], r % 250),
            }
        })
        .collect()
}

fn main() {
    let started = Instant::now();
    let queue: Arc<Queue<(usize, String)>> = Queue::with_capacity(8);
    let handled = Arc::new(AtomicUsize::new(0));
    let workers: Vec<_> = (0..4)
        .map(|_| {
            let queue = Arc::clone(&queue);
            let handled = Arc::clone(&handled);
            thread::spawn(move || {
                let mut stats = Stats::default();
                while let Some((number, line)) = queue.pop() {
                    stats.record(number, &line);
                    handled.fetch_add(1, Ordering::Relaxed);
                }
                stats
            })
        })
        .collect();
    for (i, line) in lines().into_iter().enumerate() {
        queue.push((i + 1, line)).expect("the queue is open");
    }
    queue.close();
    let mut stats = workers
        .into_iter()
        .map(|w| w.join().unwrap())
        .fold(Stats::default(), Stats::merge);
    stats.bad.sort();
    println!("handled {}", handled.load(Ordering::SeqCst));
    for (level, n) in &stats.by_level {
        println!("{:<6}{:>5}", format!("{level:?}"), n);
    }
    let mut names: Vec<&String> = stats.by_service.keys().collect();
    names.sort_unstable();
    for name in names {
        let mut times = stats.by_service[name].clone();
        times.sort_unstable();
        let mean = times.iter().sum::<u64>() as f64 / times.len() as f64;
        println!(
            "{name:>8}: n={} mean={mean:.1} p50={} p95={} max={}",
            times.len(),
            percentile(&times, 0.5),
            percentile(&times, 0.95),
            times[times.len() - 1]
        );
    }
    for (number, why) in stats.bad.iter().take(4) {
        println!("line {number}: {why}");
    }
    println!("{} bad lines", stats.bad.len());
    println!("{}", started.elapsed() < Duration::from_secs(20));
}
