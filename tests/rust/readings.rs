use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::num::ParseFloatError;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq)]
struct Reading { sensor: String, value: f64, hour: u8 }

#[derive(Debug)]
enum ParseReadingError { Missing(&'static str), BadValue(ParseFloatError), BadHour(std::num::ParseIntError), OutOfRange(u8) }

impl fmt::Display for ParseReadingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(field) => write!(f, "missing field `{field}`"),
            Self::BadValue(e) => write!(f, "bad value: {e}"),
            Self::BadHour(e) => write!(f, "bad hour: {e}"),
            Self::OutOfRange(h) => write!(f, "hour {h} is not in 0..24"),
        }
    }
}
impl Error for ParseReadingError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self { Self::BadValue(e) => Some(e), Self::BadHour(e) => Some(e), _ => None }
    }
}
impl From<ParseFloatError> for ParseReadingError { fn from(e: ParseFloatError) -> Self { Self::BadValue(e) } }
impl From<std::num::ParseIntError> for ParseReadingError { fn from(e: std::num::ParseIntError) -> Self { Self::BadHour(e) } }

impl FromStr for Reading {
    type Err = ParseReadingError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut parts = s.split(',').map(str::trim);
        let sensor = parts.next().filter(|s| !s.is_empty()).ok_or(ParseReadingError::Missing("sensor"))?.to_string();
        let value = parts.next().ok_or(ParseReadingError::Missing("value"))?.parse::<f64>()?;
        let hour: u8 = parts.next().ok_or(ParseReadingError::Missing("hour"))?.parse()?;
        if hour >= 24 { return Err(ParseReadingError::OutOfRange(hour)); }
        Ok(Reading { sensor, value, hour })
    }
}

fn load(text: &str) -> Result<Vec<Reading>, Box<dyn Error>> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.starts_with('#') { continue; }
        let r: Reading = line.parse().map_err(|e| format!("line {}: {}", i + 1, e))?;
        out.push(r);
    }
    if out.is_empty() { return Err("no readings".into()); }
    Ok(out)
}

fn main() -> Result<(), Box<dyn Error>> {
    let readings = load("# sensor, value, hour\nkitchen, 21.5, 7\nroof, -3.25, 7\nkitchen, 23.0, 19")?;
    let mut by: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for r in &readings { by.entry(r.sensor.as_str()).or_default().push(r.value); }
    for (name, values) in &by {
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        println!("{:<10}{:>8.2}", name, mean);
    }
    for bad in ["", "x", "x,abc,1", "x,1.0,900", "x,1.0,30", "x,1.0,"] {
        match bad.parse::<Reading>() {
            Ok(r) => println!("{:?}", r),
            Err(e) => { println!("{e} / {e:?}"); if let Some(s) = e.source() { println!("  caused by {}", s); } }
        }
    }
    println!("{}", load("a,b,c").unwrap_err());
    println!("{:?}", load("#").map(|v| v.len()).map_err(|e| e.to_string()));
    let n: i32 = "42".parse()?;
    println!("{n}");
    Ok(())
}
