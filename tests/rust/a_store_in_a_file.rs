use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

#[derive(Debug)]
enum StoreError {
    Io(io::Error),
    Corrupt { line: usize, text: String },
    Missing(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io(_) => write!(f, "io error"),
            StoreError::Corrupt { line, text } => write!(f, "line {line} is corrupt: {text:?}"),
            StoreError::Missing(key) => write!(f, "no such key: {key}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<io::Error> for StoreError {
    fn from(e: io::Error) -> Self {
        StoreError::Io(e)
    }
}

type Result<T> = std::result::Result<T, StoreError>;

struct Store {
    path: PathBuf,
    entries: BTreeMap<String, String>,
    log: BufWriter<File>,
    writes: u32,
}

impl Store {
    fn open(path: impl AsRef<Path>) -> Result<Store> {
        let path = path.as_ref().to_path_buf();
        let mut entries = BTreeMap::new();
        if path.exists() {
            let file = File::open(&path)?;
            for (i, line) in BufReader::new(file).lines().enumerate() {
                let line = line?;
                if line.is_empty() {
                    continue;
                }
                let mut parts = line.splitn(3, '\t');
                match (parts.next(), parts.next(), parts.next()) {
                    (Some("set"), Some(k), Some(v)) => {
                        entries.insert(k.to_string(), v.to_string());
                    }
                    (Some("del"), Some(k), None) => {
                        entries.remove(k);
                    }
                    _ => return Err(StoreError::Corrupt { line: i + 1, text: line.clone() }),
                }
            }
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Store { path, entries, log: BufWriter::new(file), writes: 0 })
    }

    fn set(&mut self, key: &str, value: &str) -> Result<Option<String>> {
        writeln!(self.log, "set\t{}\t{}", key, value)?;
        self.writes += 1;
        Ok(self.entries.insert(key.to_owned(), value.to_owned()))
    }

    fn get(&self, key: &str) -> Result<&str> {
        self.entries
            .get(key)
            .map(|v| v.as_str())
            .ok_or_else(|| StoreError::Missing(key.to_string()))
    }

    fn remove(&mut self, key: &str) -> Result<String> {
        let old = self
            .entries
            .remove(key)
            .ok_or_else(|| StoreError::Missing(key.to_string()))?;
        writeln!(self.log, "del\t{key}")?;
        self.writes += 1;
        Ok(old)
    }

    fn compact(&mut self) -> Result<()> {
        self.log.flush()?;
        let temp = self.path.with_extension("tmp");
        {
            let mut out = BufWriter::new(File::create(&temp)?);
            for (k, v) in &self.entries {
                writeln!(out, "set\t{k}\t{v}")?;
            }
            out.flush()?;
        }
        fs::rename(&temp, &self.path)?;
        self.log = BufWriter::new(OpenOptions::new().append(true).open(&self.path)?);
        self.writes = 0;
        Ok(())
    }

    fn prefix<'a>(&'a self, p: &'a str) -> impl Iterator<Item = (&'a String, &'a String)> + 'a {
        self.entries.iter().filter(move |(k, _)| k.starts_with(p))
    }
}

fn run() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("kv-demo-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let path = dir.join("store.log");
    {
        let mut store = Store::open(&path)?;
        store.set("user:1", "Ada")?;
        store.set("user:2", "Linus")?;
        store.set("color", "green")?;
        if let Some(old) = store.set("user:1", "Grace")? {
            println!("replaced {old}");
        }
        println!("removed {}", store.remove("color")?);
        match store.remove("color") {
            Err(e @ StoreError::Missing(_)) => println!("error: {e}"),
            other => println!("unexpected {:?}", other.is_ok()),
        }
        store.log.flush()?;
        println!("{} writes, {} bytes", store.writes, fs::metadata(&path)?.len());
    }
    let mut store = Store::open(&path)?;
    println!("user:1 is {}", store.get("user:1")?);
    for (k, v) in store.prefix("user:") {
        println!("  {k} = {v}");
    }
    store.compact()?;
    let text = fs::read_to_string(&path)?;
    print!("{text}");
    drop(store);
    fs::write(&path, "set\ta\t1\nwhat\n")?;
    if let Err(e) = Store::open(&path) {
        println!("{e}");
        println!("{e:?}");
    }
    fs::remove_dir_all(&dir)?;
    let missing = Store::open(dir.join("no").join("way"));
    println!("{}", missing.is_err());
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("failed: {e}");
        std::process::exit(1);
    }
}
