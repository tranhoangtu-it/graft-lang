mod config {
    pub mod error {
        use std::fmt;
        #[derive(Debug, PartialEq)]
        pub enum ConfigError {
            MissingKey(&'static str),
            BadValue { key: String, value: String },
            Syntax(usize),
        }
        impl fmt::Display for ConfigError {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                match self {
                    Self::MissingKey(k) => write!(f, "missing key `{k}`"),
                    Self::BadValue { key, value } => write!(f, "bad value `{value}` for `{key}`"),
                    Self::Syntax(line) => write!(f, "syntax error in line {line}"),
                }
            }
        }
        impl std::error::Error for ConfigError {}
        pub type Result<T> = std::result::Result<T, ConfigError>;
    }

    use error::{ConfigError, Result};
    use std::collections::BTreeMap;

    #[derive(Debug, Clone, PartialEq)]
    pub struct Config {
        pub host: String,
        pub port: u16,
        pub verbose: bool,
    }

    fn pairs(text: &str) -> Result<BTreeMap<String, String>> {
        let mut map = BTreeMap::new();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line.split_once('=').ok_or(ConfigError::Syntax(i + 1))?;
            map.insert(key.trim().to_string(), value.trim().to_string());
        }
        Ok(map)
    }

    pub fn parse(text: &str) -> Result<Config> {
        let map = pairs(text)?;
        let host = map
            .get("host")
            .cloned()
            .ok_or(ConfigError::MissingKey("host"))?;
        let port = match map.get("port") {
            Some(p) => p.parse().map_err(|_| ConfigError::BadValue {
                key: "port".to_string(),
                value: p.clone(),
            })?,
            None => 80,
        };
        let verbose = map.get("verbose").map(|v| v == "yes").unwrap_or(false);
        Ok(Config {
            host,
            port,
            verbose,
        })
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let good = "# a comment\nhost = example.org\nport = 8080\nverbose = yes\n";
    println!("{:?}", config::parse(good)?);
    for text in [
        "port = 1",
        "host = a\nport = x",
        "host = a\nnothing",
        "host=b",
    ] {
        match config::parse(text) {
            Ok(c) => println!("{} {} {}", c.host, c.port, c.verbose),
            Err(e @ config::error::ConfigError::Syntax(_)) => println!("syntax: {e}"),
            Err(e) => println!("{e}"),
        }
    }
    Ok(())
}
