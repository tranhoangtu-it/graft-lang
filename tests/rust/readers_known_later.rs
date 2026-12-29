use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
fn open(path: &str) -> io::Result<Box<dyn BufRead>> { Ok(if path == "-" { Box::new(io::stdin().lock()) } else { Box::new(BufReader::new(File::open(path)?)) }) }
fn main() -> io::Result<()> {
    let p = std::env::temp_dir().join("graft-io02.txt"); std::fs::write(&p, "a b\nc\n")?;
    let path = p.to_str().unwrap().to_string();
    for (i, line) in open(&path)?.lines().enumerate() { println!("{i} {}", line?); }
    let reader: Box<dyn BufRead> = if path == "-" { Box::new(io::stdin().lock()) } else { Box::new(BufReader::new(File::open(&path)?)) };
    let words: usize = reader.lines().map(|l| l.unwrap().split_whitespace().count()).sum(); println!("{words}");
    for to_file in [true, false] {
        let mut out: Box<dyn Write> = if to_file { Box::new(File::create(&path)?) } else { Box::new(io::stdout()) };
        writeln!(out, "to {}", if to_file { "file" } else { "screen" })?; out.flush()?;
    }
    print!("{}", std::fs::read_to_string(&path)?);
    let mut sinks: Vec<Box<dyn Write>> = vec![Box::new(io::stdout()), Box::new(io::sink()), Box::new(File::create(&path)?)];
    for (i, s) in sinks.iter_mut().enumerate() { writeln!(s, "sink {i}")?; }
    drop(sinks); print!("{}", std::fs::read_to_string(&path)?); std::fs::remove_file(&path)?;
    Ok(())
}
