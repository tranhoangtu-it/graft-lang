use std::error::Error;
use std::fmt;

#[derive(Debug)]
struct ConfigError {
    line: usize,
    message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl Error for ConfigError {}

#[derive(Debug, Default, Clone)]
struct Config {
    name: String,
    port: u16,
    ratio: f64,
    tags: Vec<String>,
    verbose: bool,
}

fn parse_config(text: &str) -> Result<Config, Box<dyn Error>> {
    let mut config = Config::default();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once('=') {
            Some((k, v)) => (k.trim(), v.trim()),
            None => {
                return Err(Box::new(ConfigError { line: i + 1, message: format!("expected key=value, got {:?}", line) }))
            }
        };
        match key {
            "name" => config.name = value.to_string(),
            "port" => config.port = value.parse()?,
            "ratio" => config.ratio = value.parse::<f64>()?,
            "tags" => config.tags = value.split(',').map(|s| s.trim().to_string()).collect(),
            "verbose" => config.verbose = value.parse()?,
            other => return Err(format!("unknown key: {}", other).into()),
        }
    }
    if config.name.is_empty() {
        return Err("missing name".into());
    }
    Ok(config)
}

fn main() -> Result<(), Box<dyn Error>> {
    let good = "# comment\nname = server\nport = 8080\nratio = 0.75\ntags = a, b , c\nverbose = true\n";
    let config = parse_config(good)?;
    println!("{:?}", config);
    println!("{} {} {}", config.name, config.port, config.tags.len());
    let bad = [
        "name = x\nport = 99999",
        "name = x\nport = abc",
        "name = x\nratio = 1.2.3",
        "name = x\nverbose = yes",
        "name = x\nwhat",
        "color = red",
        "port = 1",
    ];
    for text in bad.iter() {
        match parse_config(text) {
            Ok(c) => println!("ok {:?}", c),
            Err(e) => println!("error: {}", e),
        }
    }
    let n: i32 = "17".parse()?;
    println!("{}", n);
    Ok(())
}