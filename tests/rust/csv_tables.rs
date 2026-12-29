use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
#[derive(Debug)]
enum CsvError { Columns { line: usize, expected: usize, got: usize }, Quote(usize), Number { line: usize, source: std::num::ParseFloatError } }
impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Columns { line, expected, got } => write!(f, "line {}: expected {} columns, got {}", line, expected, got),
            CsvError::Quote(line) => write!(f, "line {}: unclosed quote", line),
            CsvError::Number { line, source } => write!(f, "line {}: {}", line, source),
        }
    }
}
impl Error for CsvError { fn source(&self) -> Option<&(dyn Error + 'static)> { match self { CsvError::Number { source, .. } => Some(source), _ => None } } }
fn split_line(line: &str, no: usize) -> Result<Vec<String>, CsvError> {
    let mut out = Vec::new(); let mut cur = String::new(); let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => { cur.push('"'); chars.next(); }
            ('"', _) => quoted = !quoted,
            (',', false) => out.push(std::mem::take(&mut cur)),
            (c, _) => cur.push(c),
        }
    }
    if quoted { return Err(CsvError::Quote(no)); }
    out.push(cur);
    Ok(out)
}
#[derive(Debug)] struct Table { header: Vec<String>, rows: Vec<Vec<String>> }
impl Table {
    fn parse(text: &str) -> Result<Table, CsvError> {
        let mut lines = text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty());
        let header = match lines.next() { Some((i, l)) => split_line(l, i + 1)?, None => vec![] };
        let mut rows = vec![];
        for (i, l) in lines {
            let row = split_line(l, i + 1)?;
            if row.len() != header.len() { return Err(CsvError::Columns { line: i + 1, expected: header.len(), got: row.len() }); }
            rows.push(row);
        }
        Ok(Table { header, rows })
    }
    fn column(&self, name: &str) -> Option<usize> { self.header.iter().position(|h| h == name) }
    fn sum_by(&self, key: &str, val: &str) -> Result<BTreeMap<String, f64>, Box<dyn Error>> {
        let k = self.column(key).ok_or("no key column")?;
        let v = self.column(val).ok_or_else(|| format!("no column {}", val))?;
        let mut m = BTreeMap::new();
        for (i, r) in self.rows.iter().enumerate() {
            let n: f64 = r[v].parse().map_err(|e| CsvError::Number { line: i + 2, source: e })?;
            *m.entry(r[k].clone()).or_insert(0.0) += n;
        }
        Ok(m)
    }
}
fn main() -> Result<(), Box<dyn Error>> {
    let t = Table::parse("city,kind,amount\nRome,\"a, b\",1.5\nOslo,x,2\nRome,\"say \"\"hi\"\"\",3.25\n")?;
    println!("{:?}", t.rows[2]);
    for (k, v) in &t.sum_by("city", "amount")? { println!("{k:>6}: {v:.2}"); }
    println!("{}", t.sum_by("city", "nope").unwrap_err());
    println!("{}", t.sum_by("city", "kind").unwrap_err());
    println!("{}", Table::parse("a,b\n1").unwrap_err());
    println!("{:?}", Table::parse("a,\"b").map(|t| t.header.len()).map_err(|e| e.to_string()));
    let widths: Vec<usize> = (0..t.header.len()).map(|c| t.rows.iter().map(|r| r[c].len()).chain(std::iter::once(t.header[c].len())).max().unwrap_or(0)).collect();
    for r in std::iter::once(&t.header).chain(t.rows.iter()) {
        println!("|{}|", r.iter().zip(&widths).map(|(c, w)| format!(" {:<w$} ", c, w = w)).collect::<Vec<_>>().join("|"));
    }
    Ok(())
}
