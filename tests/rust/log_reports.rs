use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};

#[derive(Debug)]
enum LogError { Io(io::Error), Line { at: usize, why: String }, Number(std::num::ParseIntError) }
impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LogError::Io(_) => write!(f, "cannot read"),
            LogError::Line { at, why } => write!(f, "line {at}: {why}"),
            LogError::Number(e) => write!(f, "bad number: {e}"),
        }
    }
}
impl Error for LogError {}
impl From<io::Error> for LogError { fn from(e: io::Error) -> Self { LogError::Io(e) } }
impl From<std::num::ParseIntError> for LogError { fn from(e: std::num::ParseIntError) -> Self { LogError::Number(e) } }

struct Entry { who: String, ms: u64 }

fn read(path: &str) -> Result<Vec<Entry>, LogError> {
    let reader = BufReader::new(File::open(path)?);
    let mut all = Vec::new();
    for (at, line) in reader.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() { continue; }
        let (who, ms) = line.split_once('=').ok_or_else(|| LogError::Line { at: at + 1, why: format!("no `=` in {:?}", line) })?;
        all.push(Entry { who: who.trim().to_string(), ms: ms.trim().parse()? });
    }
    Ok(all)
}

struct Windows2<'a> { all: &'a [Entry], at: usize }
impl<'a> Iterator for Windows2<'a> {
    type Item = (u64, u64);
    fn next(&mut self) -> Option<Self::Item> {
        let pair = (self.all.get(self.at)?.ms, self.all.get(self.at + 1)?.ms);
        self.at += 1;
        Some(pair)
    }
}

trait Report { fn line(&self) -> String; }
struct Total(u64);
struct PerName(BTreeMap<String, u64>);
impl Report for Total { fn line(&self) -> String { format!("total {}", self.0) } }
impl Report for PerName { fn line(&self) -> String { self.0.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>().join(" ") } }

fn reports(path: &str) -> Result<Vec<Box<dyn Report>>, Box<dyn Error>> {
    let all = read(path)?;
    if all.is_empty() { return Err(Box::from("nothing in there")); }
    let mut per: BTreeMap<String, u64> = BTreeMap::new();
    for e in &all { *per.entry(e.who.clone()).or_insert(0) += e.ms; }
    let rises = Windows2 { all: &all, at: 0 }.filter(|(a, b)| b > a).count();
    println!("rises {rises}");
    Ok(vec![Box::new(Total(all.iter().map(|e| e.ms).sum())), Box::new(PerName(per))])
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::temp_dir().join(format!("graft-merged-{}.txt", std::process::id()));
    let path = path.to_str().unwrap().to_string();
    for text in ["a = 5\nb=7\n\na=6\nc=9\n", "a=5\nb 7\n", "a=x\n", "\n"] {
        let mut f = File::create(&path)?;
        f.write_all(text.as_bytes())?;
        drop(f);
        match reports(&path) {
            Ok(all) => { for r in all.iter() { println!("{}", r.line()); } }
            Err(e) => println!("error: {e}"),
        }
    }
    fs::remove_file(&path)?;
    match read(&path) { Err(LogError::Io(_)) => println!("gone"), Err(e) => println!("{e}"), Ok(_) => println!("still there") }
    Ok(())
}
