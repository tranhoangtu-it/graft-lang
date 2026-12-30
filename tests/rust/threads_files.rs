use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::sync::{Arc, Mutex, RwLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

fn main() -> std::io::Result<()> {
    let dir = std::env::temp_dir().join(format!("graft-threads-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let log = Arc::new(Mutex::new(BufWriter::new(File::create(dir.join("log.txt"))?)));
    let threads: Vec<_> = (0..6).map(|i| {
        let log = Arc::clone(&log);
        let path = dir.join(format!("part-{i}.txt"));
        thread::spawn(move || -> std::io::Result<usize> {
            let mut file = File::create(&path)?;
            for k in 0..100 { writeln!(file, "{} {}", i, k)?; }
            drop(file);
            let mut sum = 0;
            for line in BufReader::new(File::open(&path)?).lines() { sum += line?.len(); }
            writeln!(log.lock().unwrap(), "part {i} has {sum}")?;
            Ok(sum)
        })
    }).collect();
    let mut total = 0;
    for t in threads { total += t.join().unwrap()?; }
    log.lock().unwrap().flush()?;
    let mut lines: Vec<String> = fs::read_to_string(dir.join("log.txt"))?.lines().map(String::from).collect();
    lines.sort();
    println!("{total} {:?}", lines);
    let missing = thread::spawn(|| fs::read_to_string("no-such-file-here.txt").is_err()).join().unwrap();
    println!("{missing}");
    fs::remove_dir_all(&dir)?;
    std::env::set_var("GRAFT_THREADS", "yes");
    println!("{:?}", thread::spawn(|| std::env::var("GRAFT_THREADS")).join().unwrap());
    let start = Instant::now();
    let sleepers: Vec<_> = (0..20).map(|_| thread::spawn(|| thread::sleep(Duration::from_millis(200)))).collect();
    for s in sleepers { s.join().unwrap(); }
    println!("{}", start.elapsed() >= Duration::from_millis(200) && start.elapsed() < Duration::from_millis(3000));
    let settings = Arc::new(RwLock::new((Duration::from_millis(5), start)));
    let (tx, rx) = mpsc::sync_channel::<Duration>(1);
    let s = settings.clone();
    thread::spawn(move || { let wait = s.read().unwrap().0; tx.send(wait * 2).unwrap(); });
    println!("{:?}", rx.recv().unwrap());
    Ok(())
}
