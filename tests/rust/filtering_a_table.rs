use std::io::{self, BufRead, Write};
use std::collections::BTreeMap;
#[derive(Debug)] enum CsvError { Io(io::Error), Columns { line: usize, want: usize, got: usize }, NoColumn(String) }
impl From<io::Error> for CsvError { fn from(e: io::Error) -> Self { CsvError::Io(e) } }
impl std::fmt::Display for CsvError { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { match self { Self::Io(e) => write!(f, "io: {e}"), Self::Columns { line, want, got } => write!(f, "line {line}: {got} columns, not {want}"), Self::NoColumn(c) => write!(f, "no column {c}") } } }
struct Filter<'a> { column: &'a str, keep: Box<dyn Fn(&str) -> bool + 'a> }
fn run<R, W>(input: R, output: &mut W, filter: &Filter) -> Result<usize, CsvError> where R: BufRead, W: Write {
    let mut lines = input.lines(); let header = match lines.next() { Some(h) => h?, None => return Ok(0) }; let names: Vec<&str> = header.split(',').collect();
    let at = names.iter().position(|n| *n == filter.column).ok_or_else(|| CsvError::NoColumn(filter.column.to_string()))?; writeln!(output, "{header}")?; let mut kept = 0;
    for (i, line) in lines.enumerate() { let line = line?; let cells: Vec<_> = line.split(',').map(str::trim).collect(); if cells.len() != names.len() { return Err(CsvError::Columns { line: i + 2, want: names.len(), got: cells.len() }); } if (filter.keep)(cells[at]) { writeln!(output, "{}", cells.join(","))?; kept += 1; } } Ok(kept)
}
fn totals(input: impl BufRead) -> io::Result<BTreeMap<String, i64>> { let mut m = BTreeMap::new(); for line in input.lines().skip(1) { let line = line?; let mut it = line.split(','); if let (Some(k), Some(Ok(v))) = (it.next(), it.next().map(|v| v.trim().parse::<i64>())) { *m.entry(k.to_string()).or_insert(0) += v; } } Ok(m) }
fn main() -> Result<(), CsvError> {
    let data = b"name,n\na, 1\nb,20\na,30\n"; let mut out = Vec::new(); let f = Filter { column: "n", keep: Box::new(|v| v.parse::<i32>().map_or(false, |n| n > 10)) };
    println!("{}", run(&data[..], &mut out, &f)?); print!("{}", String::from_utf8_lossy(&out)); println!("{:?}", totals(&data[..])?);
    for bad in [&b"x\n1"[..], b"n,m\n1", b""] { let mut o = vec![]; match run(bad, &mut o, &f) { Ok(n) => println!("{n} {}", o.len()), Err(e) => println!("{e}") } }
    let stdout = io::stdout(); let mut lock = stdout.lock(); run(&data[..], &mut lock, &Filter { column: "name", keep: Box::new(|v| v == "a") })?; lock.flush()?; Ok(())
}
