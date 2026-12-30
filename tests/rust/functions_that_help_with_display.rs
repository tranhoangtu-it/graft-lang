use std::fmt;
struct Temp(f64);
impl fmt::Display for Temp { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { if self.0.is_nan() { return Err(fmt::Error); } write!(f, "{:.1}C", self.0) } }
struct Table { head: Vec<String>, rows: Vec<Vec<f64>> }
impl Table {
    fn line(&self, f: &mut fmt::Formatter<'_>, n: usize) -> fmt::Result { writeln!(f, "+{}+", "-".repeat(n)) }
    fn cells<T: fmt::Display>(f: &mut fmt::Formatter<'_>, r: &[T]) -> fmt::Result { f.write_str("|")?; for c in r { write!(f, "{:>6}|", c.to_string())?; } writeln!(f) }
}
impl fmt::Display for Table { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { self.line(f, 13)?; Table::cells(f, &self.head)?; for r in &self.rows { Self::cells(f, r)?; } self.line(f, 13) } }
fn main() { println!("{}", Temp(21.55)); let t = Table { head: vec!["a".into(), "bb".into()], rows: vec![vec![1.0, 2.5], vec![3.25, 4.0]] }; print!("{t}"); }