use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
struct Config { pattern: String, paths: Vec<PathBuf>, ignore_case: bool, count_only: bool, line_numbers: bool, context: usize }

#[derive(Debug, PartialEq)]
enum ConfigError { MissingPattern, UnknownFlag(char), BadNumber(String) }

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingPattern => f.write_str("no pattern given"),
            Self::UnknownFlag(c) => write!(f, "unknown flag -{c}"),
            Self::BadNumber(s) => write!(f, "not a number: {s}"),
        }
    }
}
impl Error for ConfigError {}

impl Config {
    fn parse<I>(args: I) -> Result<Config, ConfigError> where I: IntoIterator<Item = String> {
        let mut config = Config::default();
        let mut args = args.into_iter().peekable();
        while let Some(arg) = args.next() {
            if let Some(n) = arg.strip_prefix("-C") {
                let n = if n.is_empty() { args.next().unwrap_or_default() } else { n.to_string() };
                config.context = n.parse().map_err(|_| ConfigError::BadNumber(n.clone()))?;
            } else if arg.starts_with('-') && arg.len() > 1 {
                for c in arg.chars().skip(1) {
                    match c {
                        'i' => config.ignore_case = true,
                        'c' => config.count_only = true,
                        'n' => config.line_numbers = true,
                        other => return Err(ConfigError::UnknownFlag(other)),
                    }
                }
            } else if config.pattern.is_empty() {
                config.pattern = arg;
            } else {
                config.paths.push(PathBuf::from(arg));
            }
        }
        if config.pattern.is_empty() { Err(ConfigError::MissingPattern) } else { Ok(config) }
    }
}

struct Matcher { needle: String, ignore_case: bool }
impl Matcher {
    fn new(c: &Config) -> Self { Self { needle: if c.ignore_case { c.pattern.to_lowercase() } else { c.pattern.clone() }, ignore_case: c.ignore_case } }
    fn is_match(&self, line: &str) -> bool {
        if self.ignore_case { line.to_lowercase().contains(&self.needle) } else { line.contains(self.needle.as_str()) }
    }
}

fn search<R: BufRead, W: Write>(reader: R, matcher: &Matcher, config: &Config, name: Option<&str>, out: &mut W) -> io::Result<usize> {
    let lines = reader.lines().collect::<Result<Vec<_>, _>>()?;
    let hits: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| matcher.is_match(l)).map(|(i, _)| i).collect();
    let prefix = name.map(|n| format!("{n}:")).unwrap_or_default();
    if config.count_only { writeln!(out, "{prefix}{}", hits.len())?; return Ok(hits.len()); }
    let mut last: Option<usize> = None;
    for &hit in &hits {
        let from = hit.saturating_sub(config.context);
        let to = (hit + config.context).min(lines.len() - 1);
        for i in from..=to {
            if last.map_or(false, |l| i <= l) { continue; }
            if config.context > 0 && last.is_some_and(|l| i > l + 1) { writeln!(out, "--")?; }
            let mark = if hits.contains(&i) { ':' } else { '-' };
            if config.line_numbers { write!(out, "{prefix}{}{mark}", i + 1)?; } else { write!(out, "{prefix}")?; }
            writeln!(out, "{}", lines[i])?;
            last = Some(i);
        }
    }
    Ok(hits.len())
}

fn run(config: &Config, root: &Path) -> Result<usize, Box<dyn Error>> {
    let matcher = Matcher::new(config);
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut total = 0;
    for path in &config.paths {
        let file = fs::File::open(root.join(path)).map_err(|e| format!("{}: {:?}", path.display(), e.kind()))?;
        let name = (config.paths.len() > 1).then(|| path.to_string_lossy().into_owned());
        total += search(BufReader::new(file), &matcher, config, name.as_deref(), &mut out)?;
    }
    out.flush()?;
    Ok(total)
}

fn main() -> Result<(), Box<dyn Error>> {
    let root = env::temp_dir().join(format!("minigrep-{}", std::process::id()));
    fs::create_dir_all(&root)?;
    fs::write(root.join("a.txt"), "The cat\nsat on\nthe mat\nand\nTHE END\n")?;
    fs::write(root.join("b.txt"), "nothing here\nbut the last line\n")?;
    for line in ["the a.txt", "-i the a.txt b.txt", "-n -C1 mat a.txt", "-ic the a.txt b.txt", "-z x", "-C x y", "", "x missing.txt"] {
        println!("$ grep {line}");
        match Config::parse(line.split_whitespace().map(String::from)) {
            Err(e) => println!("error: {e} ({e:?})"),
            Ok(c) => match run(&c, &root) { Ok(n) => println!("[{n}]"), Err(e) => println!("error: {e}") },
        }
    }
    fs::remove_dir_all(&root)?;
    Ok(())
}
